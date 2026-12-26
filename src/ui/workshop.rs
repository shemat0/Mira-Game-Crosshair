use super::*;
use std::{
    collections::BTreeMap,
    io::Read,
    os::windows::{fs::MetadataExt, process::CommandExt},
    process::Command,
    sync::mpsc,
    time::Duration,
};

const BROWSE: &str = "https://steamcommunity.com/workshop/browse/?appid=1366800&section=readytouseitems&browsesort=trend";
const DETAILS: &str = "https://steamcommunity.com/sharedfiles/filedetails/?id=";
const CDN: &str = "https://images.steamusercontent.com/ugc/";
type Local = BTreeMap<u64, PathBuf>;
#[derive(Default)]
pub(super) struct Browser {
    pub refresh: bool,
    query: String,
    pub(super) page: usize,
    local: Local,
    items: Vec<Item>,
    pub(super) rx: Option<mpsc::Receiver<Event>>,
    failed: bool,
}
pub(super) struct Item {
    id: u64,
    name: String,
    url: String,
    thumb: Option<TextureHandle>,
}
pub(super) enum Event {
    List(Local, Option<Vec<Item>>),
    Preview(usize, ColorImage),
}

fn installed() -> Local {
    let mut files = Local::new();
    let Ok(root) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Valve\Steam")
        .and_then(|k| k.get_value::<String, _>("SteamPath"))
    else {
        return files;
    };
    let mut roots = vec![PathBuf::from(root)];
    if let Ok(data) = std::fs::read_to_string(roots[0].join("steamapps/libraryfolders.vdf")) {
        for line in data.lines() {
            let mut parts = line.split('"');
            if parts.nth(1) == Some("path")
                && let Some(s) = parts.nth(1)
            {
                let path = PathBuf::from(s.replace(r"\\", r"\"));
                if s.as_bytes().get(1) == Some(&b':') && path.is_absolute() {
                    roots.push(path)
                }
            }
        }
    }
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root.join("steamapps/workshop/content/1366800")) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(id) = entry.file_name().to_string_lossy().parse::<u64>() else {
                continue;
            };
            let dir = entry.path();
            if let Ok(_lock) = presets::lock_dir(&dir) {
                let path = dir.join("crosshairImage.json");
                if regular(&path) {
                    files.insert(id, path);
                }
            }
        }
    }
    files
}
fn regular(p: &std::path::Path) -> bool {
    p.symlink_metadata().is_ok_and(|m| {
        m.is_file() && m.file_attributes() & 0x400 == 0 && m.len() <= 16 * 1024 * 1024
    })
}
fn local_preview(path: &std::path::Path) -> Option<Vec<u8>> {
    let dir = path.parent()?;
    let _lock = presets::lock_dir(dir).ok()?;
    let p = dir.join("preview.png");
    if !regular(&p) {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(p)
        .ok()?
        .take(2097152)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}
fn fetch(url: &str) -> Option<Vec<u8>> {
    let curl = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32/curl.exe");
    let out = Command::new(curl)
        .creation_flags(0x08000000)
        .args([
            "-q",
            "-gfsS",
            "--max-time",
            "10",
            "--max-filesize",
            "4194304",
            "--proto",
            "=https",
            "--",
            url,
        ])
        .output()
        .ok()?;
    out.status.success().then_some(out.stdout)
}
fn open(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let steam = format!("steam://openurl/{url}");
    for target in [steam.as_str(), url] {
        let w: Vec<_> = target.encode_utf16().chain([0]).collect();
        unsafe {
            let result = ShellExecuteW(
                std::ptr::null_mut(),
                std::ptr::null(),
                w.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            );
            if result as usize > 32 {
                break;
            }
        }
    }
}
fn catalog(html: &str) -> Vec<Item> {
    let mut items = Vec::new();
    for part in html.split(DETAILS).skip(1) {
        let Some((id, body)) = part.split_once('"') else {
            continue;
        };
        let Ok(id) = id.parse::<u64>() else { continue };
        let Some((body, _)) = body.split_once("</a>") else {
            continue;
        };
        let Some((_, img)) = body.split_once("<img ") else {
            continue;
        };
        let attr = |key: &str| img.split_once(key)?.1.split_once('"').map(|x| x.0);
        let Some(url) = attr("src=\"") else { continue };
        if !url.starts_with(CDN) || url.len() > 1024 || items.iter().any(|i: &Item| i.id == id) {
            continue;
        }
        let name = attr("alt=\"")
            .unwrap_or("")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&amp;", "&");
        items.push(Item {
            id,
            name,
            url: url.replace("&amp;", "&"),
            thumb: None,
        });
        if items.len() == 30 {
            break;
        }
    }
    items
}
fn online(page: usize, query: &str) -> Option<Vec<Item>> {
    let search: String = query.trim().bytes().map(|b| format!("%{b:02X}")).collect();
    let bytes = fetch(&format!("{BROWSE}&p={page}&searchtext={search}"))?;
    let html = std::str::from_utf8(&bytes).ok()?;
    let items = catalog(html);
    if items.is_empty() && !html.contains(r#"\"total\":0"#) {
        return None;
    }
    Some(items)
}
impl Browser {
    fn load(&mut self, local_only: bool) {
        self.refresh = false;
        self.items.clear();
        self.failed = false;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let page = self.page.max(1);
        self.page = page;
        let query = self.query.clone();
        std::thread::spawn(move || {
            let local = installed();
            let items = if local_only {
                Some(
                    local
                        .keys()
                        .skip((page - 1) * 30)
                        .take(30)
                        .map(|&id| Item {
                            id,
                            name: format!("Steam {id}"),
                            url: String::new(),
                            thumb: None,
                        })
                        .collect(),
                )
            } else {
                online(page, &query)
            };
            let jobs: Vec<_> = items
                .iter()
                .flatten()
                .map(|i| (i.url.clone(), local.get(&i.id).cloned()))
                .collect();
            if tx.send(Event::List(local, items)).is_err() {
                return;
            }
            for (i, (url, path)) in jobs.into_iter().enumerate() {
                let bytes = path
                    .and_then(|p| local_preview(&p))
                    .or_else(|| (!url.is_empty()).then(|| fetch(&url)).flatten());
                if let Some(im) = bytes.and_then(|b| crate::import::thumbnail(&b)) {
                    let im = if im.width().max(im.height()) > 160 {
                        image::DynamicImage::ImageRgba8(im)
                            .thumbnail(160, 160)
                            .into_rgba8()
                    } else {
                        im
                    };
                    let color = ColorImage::from_rgba_unmultiplied(
                        [im.width() as _, im.height() as _],
                        &im,
                    );
                    if tx.send(Event::Preview(i, color)).is_err() {
                        return;
                    }
                }
            }
        });
    }
    fn poll(&mut self, ui: &Ui) {
        while let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(Event::List(local, items)) => {
                    self.local = local;
                    self.failed = items.is_none();
                    self.items = items.unwrap_or_default();
                }
                Ok(Event::Preview(i, color)) => {
                    self.items[i].thumb = Some(ui.ctx().load_texture(
                        "steam",
                        color,
                        TextureOptions::LINEAR,
                    ))
                }
                Err(mpsc::TryRecvError::Disconnected) => self.rx = None,
                Err(_) => {
                    ui.ctx().request_repaint_after(Duration::from_millis(80));
                    break;
                }
            }
        }
    }
}

impl App {
    pub(super) fn workshop(&mut self, ui: &mut Ui) {
        let local = self.tab == 3;
        let en = self.c.English;
        let t = |r, e| l(en, r, e);
        let (dx, dy) = (layers::extra(ui), layers::vertical(ui));
        let b = &mut self.workshop;
        if b.refresh {
            b.load(local)
        }
        b.poll(ui);
        text(ui, 56., 174., "Steam Workshop", 22., WHITE);
        if !local {
            let search = ui.place(
                rect(249., 157., 208., 34.),
                TextEdit::singleline(&mut b.query)
                    .char_limit(64)
                    .hint_text(t("Поиск по названию", "Search by title")),
            );
            if btn(ui, rect(464., 157., 78., 34.), t("Найти", "Search"), false)
                || (search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                b.page = 1;
                b.load(false)
            }
        } else {
            text(
                ui,
                249.,
                174.,
                &format!("Crosshair X   ·   {}", b.local.len()),
                16.,
                MINT,
            );
        }
        if btn(
            ui,
            rect(550., 157., 104., 34.),
            t("Обновить", "Refresh"),
            false,
        ) {
            b.load(local)
        }
        if btn(
            ui,
            rect(662., 157., 122., 34.),
            t("Открыть Steam", "Open Steam"),
            false,
        ) {
            open(BROWSE)
        }
        if b.page > 1 && btn(ui, rect(800., 157., 46., 34.), "<", false) {
            b.page -= 1;
            b.load(local)
        }
        center(
            ui,
            rect(849., 157., 60., 34.),
            &b.page.to_string(),
            16.,
            WHITE,
        );
        if (if local {
            b.page * 30 < b.local.len()
        } else {
            b.items.len() == 30
        }) && btn(ui, rect(912., 157., 46., 34.), ">", false)
        {
            b.page += 1;
            b.load(local)
        }
        text(
            ui,
            56.,
            216.,
            t(
                "Подпишитесь на прицел в Steam. После загрузки нажмите «Обновить», затем «Добавить» для сохранения в Mira.",
                "Subscribe in Steam. Once downloaded, click Refresh, then Add to save and apply in Mira.",
            ),
            14.,
            MUTED,
        );
        if b.items.is_empty() {
            let message = if b.failed {
                t(
                    "Не удалось загрузить каталог Steam. Проверьте подключение или откройте установленные прицелы.",
                    "Steam catalog unavailable. Check your connection or browse installed items.",
                )
            } else if b.rx.is_some() {
                t("Загрузка…", "Loading…")
            } else if local {
                t(
                    "В библиотеках Steam нет загруженных прицелов Crosshair X.",
                    "No downloaded Crosshair X items in Steam libraries.",
                )
            } else {
                t("Ничего не найдено", "No matches")
            };
            center(
                ui,
                rect(40., 410. + dy / 2., 940. + dx, 40.),
                message,
                16.,
                WHITE,
            );
            return;
        }
        let mut action = None;
        let mut child =
            ui.new_child(UiBuilder::new().max_rect(rect(56., 242., 908. + dx, 444. + dy)));
        let cols = ((892. + dx) / 210.).floor() as usize;
        let pitch = (892. + dx) / cols as f32;
        let w = pitch - 10.;
        child.spacing_mut().item_spacing.y = 10.;
        ScrollArea::vertical()
            .id_salt(("steam", local, b.page, &b.query))
            .show_rows(&mut child, 180., b.items.len().div_ceil(cols), |u, rows| {
                for row in rows {
                    let (strip, _) = u.allocate_exact_size(vec2(880. + dx, 180.), Sense::hover());
                    for col in 0..cols {
                        let Some(item) = b.items.get(row * cols + col) else {
                            break;
                        };
                        let (x, y) = (strip.left() + col as f32 * pitch, strip.top());
                        u.painter().rect_filled(rect(x, y, w, 180.), 9., TILE);
                        let area = rect(x + 5., y + 5., w - 10., 100.);
                        u.painter().rect_filled(area, 6., BG);
                        if let Some(tex) = &item.thumb {
                            drawtex(u, tex, area, (96. / tex.size_vec2().max_elem()).min(5.));
                        } else {
                            center(u, area, &format!("#{}", item.id), 14., MUTED);
                        }
                        if hit(u, area).clicked() {
                            open(&format!("{DETAILS}{}", item.id))
                        }
                        let title = rect(x + 5., y + 106., w - 10., 30.);
                        let mut name: String = item.name.chars().take(23).collect();
                        if item.name.chars().count() > 23 {
                            name.push('…')
                        }
                        u.painter_at(title).text(
                            title.center(),
                            Align2::CENTER_CENTER,
                            name,
                            FontId::proportional(14.),
                            WHITE,
                        );
                        u.interact(title, u.id().with(item.id), Sense::hover())
                            .on_hover_text(&item.name);
                        let path = b.local.get(&item.id);
                        if btn(
                            u,
                            rect(x + 8., y + 138., w - 16., 34.),
                            if path.is_some() {
                                t("+  Добавить", "+  Add")
                            } else {
                                t("Открыть в Steam", "View on Steam")
                            },
                            path.is_some(),
                        ) {
                            if let Some(path) = path {
                                action = Some((item.id, path.clone()))
                            } else {
                                open(&format!("{DETAILS}{}", item.id))
                            }
                        }
                    }
                }
            });
        if let Some((id, path)) = action {
            let lock = path.parent().and_then(|d| presets::lock_dir(d).ok());
            if lock.is_some()
                && regular(&path)
                && let Some(mut batch) = presets::import(&path)
            {
                for (name, _) in batch.iter_mut().flatten() {
                    if name == "Imported" {
                        *name = format!("Steam {id}")
                    }
                }
                self.import_batch(&path, batch);
            } else {
                self.notice = t(
                    "Не удалось прочитать прицел. Обновите список.",
                    "Cannot read item. Refresh the list.",
                )
                .into()
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_workshop_ids_and_steam_previews() {
        let html = format!(r#"<a href="{DETAILS}123"><img src="{CDN}1/a" alt="A &amp; B"/></a>"#);
        let results = catalog(&format!(
            "{html}{html}{}{}",
            html.replace(CDN, "https://invalid/").replace("123", "456"),
            html.replace("123", "../bad")
        ));
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "A & B");
    }
    #[test]
    #[ignore = "Uses Steam public catalog and local Steam installation"]
    fn live_workshop() {
        let list = online(1, "").unwrap();
        println!("items {}", list.len());
        assert!(crate::import::thumbnail(&fetch(&list[0].url).unwrap()).is_some());
        assert_ne!(list[0].id, online(2, "").unwrap()[0].id);
        assert!(!online(1, "dot").unwrap().is_empty());
        let local = installed();
        println!("installed {}", local.len());
        for path in local.values() {
            assert!(crate::import::load(path).unwrap()[0].is_some());
            assert!(crate::import::thumbnail(&local_preview(path).unwrap()).is_some());
        }
    }
}
