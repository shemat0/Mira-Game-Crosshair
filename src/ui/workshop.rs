use super::*;
use std::{
    collections::BTreeMap,
    io::Read,
    os::windows::{fs::MetadataExt, process::CommandExt},
    process::Command,
    sync::mpsc,
    time::Duration,
};

const DETAILS: &str = "https://steamcommunity.com/sharedfiles/filedetails/?id=";
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Source {
    Online,
    Store(u64),
    Steam(u64),
}
impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Online => f.write_str("mod.io"),
            Self::Store(n) => write!(f, "Crosshair X {n}"),
            Self::Steam(n) => write!(f, "Steam {n}"),
        }
    }
}
type Local = BTreeMap<Source, PathBuf>;
#[derive(Default)]
pub(super) struct Browser {
    pub refresh: bool,
    pages: usize,
    count: usize,
    sort: usize,
    jump: String,
    style: &'static str,
    game: &'static str,
    web: Option<web::Panel>,
    download: Option<web::Download>,
    toast: Option<(String, f64)>,
    pub(super) query: String,
    pub(super) page: usize,
    local: Local,
    items: Vec<Item>,
    pub(super) rx: Option<mpsc::Receiver<Event>>,
    failed: bool,
}
pub(super) struct Item {
    slug: String,
    id: Source,
    name: String,
    url: String,
    thumb: Option<TextureHandle>,
}
pub(super) enum Event {
    List(Local, Option<Page>),
    Preview(usize, ColorImage),
    Title(usize, String),
}

fn scan_store(dir: &std::path::Path, files: &mut Local) {
    let Ok(_lock) = presets::lock_dir(dir) else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            && let Some(id) = path
                .file_stem()
                .and_then(|n| n.to_str())
                .and_then(|n| n.parse::<u64>().ok())
            && regular(&path)
        {
            files.insert(Source::Store(id), path);
        }
    }
}
fn installed() -> Local {
    let mut files = Local::new();
    if let Some(root) = std::env::var_os("APPDATA") {
        scan_store(
            &PathBuf::from(root).join("CrosshairX/crosshair-store"),
            &mut files,
        );
    }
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
                if let Some(path) = source_file(&dir) {
                    files.insert(Source::Steam(id), path);
                }
            }
        }
    }
    files
}
fn source_file(dir: &std::path::Path) -> Option<PathBuf> {
    let json = dir.join("crosshairImage.json");
    if regular(&json) {
        return Some(json);
    }
    let mut images = vec![];
    for file in std::fs::read_dir(dir).ok()?.flatten().take(256) {
        let path = file.path();
        if !regular(&path) {
            continue;
        }
        let name = file.file_name().to_string_lossy().to_ascii_lowercase();
        if name.ends_with(".json") && name != "manifest.json" {
            return Some(path);
        }
        if name.ends_with(".zip")
            || ["png", "apng", "jpg", "jpeg", "bmp", "webp", "gif"]
                .contains(&name.rsplit('.').next()?)
        {
            images.push(path)
        }
    }
    images.sort_by_key(|p| {
        p.file_stem()
            .is_some_and(|s| s.eq_ignore_ascii_case("preview"))
    });
    images.into_iter().next()
}
fn regular(p: &std::path::Path) -> bool {
    p.symlink_metadata().is_ok_and(|m| {
        m.is_file() && m.file_attributes() & 0x400 == 0 && m.len() <= 16 * 1024 * 1024
    })
}
fn store_preview(path: &std::path::Path) -> Option<(String, image::RgbaImage)> {
    let _lock = presets::lock_dir(path.parent()?).ok()?;
    if !regular(path) {
        return None;
    }
    let (name, c) = presets::import(path)?.into_iter().flatten().next()?;
    let zoom = if c.Mode == 4 {
        (64. / crate::render::extent(&c)).min(4.)
    } else {
        2.
    };
    let img = crate::render::rgba(&crate::render::render(&c, None, zoom));
    Some((name, img))
}
fn local_preview(path: &std::path::Path) -> Option<Vec<u8>> {
    let dir = path.parent()?;
    let _lock = presets::lock_dir(dir).ok()?;
    let mut p = dir.join("preview.png");
    if !regular(&p) {
        p = path.to_owned()
    }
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
    let w: Vec<_> = url.encode_utf16().chain([0]).collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        );
    }
}

mod web;
const STYLES: &[&str] = &[
    "Funny",
    "Minimalistic",
    "Tactical",
    "Experimental",
    "Animated",
    "Utility",
    "Educational",
    "Anime",
];
const GAMES: &[&str] = &[
    "Rust",
    "Fortnite",
    "Apex Legends",
    "Counter-Strike",
    "Grand Theft Auto V",
    "Valorant",
    "Call of Duty",
    "Rainbow Six Siege",
    "Hunt: Showdown",
    "L4D2",
    "Minecraft",
    "Destiny 2",
    "PUBG",
    "DayZ",
    "TF2",
];
pub(super) struct Page {
    items: Vec<Item>,
    pages: usize,
    count: usize,
}
fn encoded(s: &str) -> String {
    s.trim().bytes().map(|b| format!("%{b:02X}")).collect()
}
fn previews(tx: mpsc::Sender<Event>, local: Local, items: Option<Page>) {
    let jobs: Vec<_> = items
        .iter()
        .flat_map(|p| &p.items)
        .map(|i| (i.url.clone(), local.get(&i.id).cloned(), i.id))
        .collect();
    if tx.send(Event::List(local, items)).is_err() {
        return;
    }
    std::thread::scope(|scope| {
        for n in 0..3 {
            let tx = &tx;
            let jobs = &jobs;
            scope.spawn(move || {
                for (i, (url, path, source)) in jobs.iter().enumerate().skip(n).step_by(3) {
                    let im = if matches!(source, Source::Store(_)) {
                        let Some((name, im)) = path.as_deref().and_then(store_preview) else {
                            continue;
                        };
                        if name != "Imported" && tx.send(Event::Title(i, name)).is_err() {
                            return;
                        }
                        Some(im)
                    } else {
                        path.as_deref()
                            .and_then(local_preview)
                            .or_else(|| (!url.is_empty()).then(|| fetch(url)).flatten())
                            .and_then(|bytes| crate::import::thumbnail(&bytes))
                    };
                    if let Some(im) = im {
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
    });
}
impl Browser {
    fn load(&mut self, local_only: bool, hwnd: HWND) {
        self.refresh = false;
        self.web = None;
        self.items.clear();
        self.failed = false;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let page = self.page.max(1);
        self.page = page;
        self.jump = page.to_string();
        let query = self.query.clone();
        let tags = [self.style, self.game];
        let sort = self.sort;
        if !local_only {
            if !web::Panel::start(&mut self.web, hwnd, &query, sort, tags, page, tx) {
                self.failed = true;
                self.rx = None;
            }
            return;
        }
        std::thread::spawn(move || {
            let local = installed();
            let items = Some(Page {
                count: local.len(),
                pages: local.len().div_ceil(30).max(1),
                items: local
                    .keys()
                    .skip((page - 1) * 30)
                    .take(30)
                    .map(|&id| Item {
                        slug: String::new(),
                        id,
                        name: id.to_string(),
                        url: String::new(),
                        thumb: None,
                    })
                    .collect(),
            });
            previews(tx, local, items);
        });
    }
    fn poll(&mut self, ui: &Ui) {
        while let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(Event::List(local, items)) => {
                    self.web = None;
                    self.local = local;
                    self.failed = items.is_none();
                    if let Some(page) = items {
                        self.pages = page.pages;
                        self.count = page.count;
                        self.items = page.items;
                    } else {
                        self.pages = 1;
                        self.count = 0;
                    }
                }
                Ok(Event::Title(i, name)) => self.items[i].name = name,
                Ok(Event::Preview(i, color)) => {
                    self.items[i].thumb = Some(ui.ctx().load_texture(
                        "catalog",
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

impl Browser {
    pub(super) fn hide(&mut self) {
        self.items.clear();
        self.rx = None;
        self.web = None;
    }
    pub(super) fn toast(&mut self, ui: &Ui) {
        if let Some((msg, end)) = &self.toast {
            if ui.input(|i| i.time) >= *end {
                self.toast = None;
                return;
            }
            let painter = ui.ctx().layer_painter(LayerId::new(
                Order::Tooltip,
                Id::new("workshop_notification"),
            ));
            let rect =
                Rect::from_center_size(pos2(ui.max_rect().center().x, 103.), vec2(520., 42.));
            painter.rect_filled(rect, 8., ACTIVE);
            painter.rect_stroke(rect, 8., Stroke::new(1f32, MINT), StrokeKind::Inside);
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                msg,
                FontId::proportional(15.),
                WHITE,
            );
            ui.ctx().request_repaint_after(Duration::from_millis(150));
        }
    }
}
fn safe_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| {
            c.is_ascii_alphanumeric() || matches!(c, 'А'..='я' | 'ё' | 'Ё' | ' ' | '_' | '-')
        })
        .take(36)
        .collect();
    if presets::valid(clean.trim()) {
        clean.trim().into()
    } else {
        "Imported".into()
    }
}
impl App {
    pub(super) fn workshop(&mut self, ui: &mut Ui) {
        let local = self.tab == 3;
        let en = self.c.English;
        let t = |r, e| l(en, r, e);
        let (dx, dy) = (layers::extra(ui), layers::vertical(ui));
        let now = ui.input(|i| i.time);
        if let Some(job) = &mut self.workshop.download {
            match job.poll() {
                Ok(Some(mut batch)) => {
                    let display = job.name.replace(['/', '\\', ':', '.'], " ");
                    let cleaned = safe_name(&display);
                    if cleaned != "Imported" {
                        for (name, _) in batch.iter_mut().flatten() {
                            if name == "Imported" {
                                *name = cleaned.clone();
                            }
                        }
                    }
                    self.workshop.download = None;
                    self.import_batch(std::path::Path::new("mod.io.zip"), batch);
                    self.added(now);
                    return;
                }
                Ok(None) => ui.ctx().request_repaint_after(Duration::from_millis(100)),
                Err(()) => {
                    self.workshop.download = None;
                    self.notice=t("Не удалось скачать ZIP с mod.io. Нажмите на картинку, чтобы открыть страницу.","Could not download mod.io ZIP. Click the preview to open the page.").into();
                }
            }
        }
        let b = &mut self.workshop;
        let mut reload = false;
        if !local {
            text(ui, 52., 175., "mod.io", 23., MINT);
            if btn(
                ui,
                rect(50., 204., 188., 34.),
                t("Импорт ZIP / JSON", "Import ZIP / JSON"),
                false,
            ) {
                self.import_file();
                self.added(now);
                return;
            }
            let mut side =
                ui.new_child(UiBuilder::new().max_rect(rect(50., 267., 191., 373. + dy)));
            ScrollArea::vertical()
                .id_salt("catalog-tags")
                .show(&mut side, |u| {
                    for (label, list, selected) in [
                        (t("СТИЛЬ", "STYLE"), STYLES, &mut b.style),
                        (t("ИГРА", "GAME"), GAMES, &mut b.game),
                    ] {
                        u.label(RichText::new(label).size(13.).color(MUTED));
                        for &tag in list {
                            let active = *selected == tag;
                            let (r, response) =
                                u.allocate_exact_size(vec2(176., 24.), Sense::click());
                            let color = if active { MINT } else { WHITE };
                            if active || response.hovered() {
                                u.painter()
                                    .rect_filled(r, 5., if active { ACTIVE } else { TILE });
                            }
                            let mark = pos2(r.left() + 11., r.center().y);
                            u.painter().circle_stroke(
                                mark,
                                5.,
                                Stroke::new(1f32, if active { MINT } else { MUTED }),
                            );
                            if active {
                                u.painter().circle_filled(mark, 3., MINT);
                            }
                            text(u, r.left() + 25., r.center().y, tag, 14., color);
                            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                *selected = if active { "" } else { tag };
                                reload = true;
                            }
                        }
                        u.add_space(10.);
                    }
                });
            if btn(
                ui,
                rect(50., 652. + dy, 188., 34.),
                t("Сбросить фильтры", "Reset filters"),
                false,
            ) {
                b.style = "";
                b.game = "";
                b.query.clear();
                b.sort = 0;
                reload = true;
            }
            let search = ui.place(
                rect(262., 155., 228., 34.),
                TextEdit::singleline(&mut b.query)
                    .id_salt("catalog_query")
                    .char_limit(64)
                    .hint_text(t("Поиск по названию", "Search by title")),
            );
            if btn(ui, rect(496., 155., 78., 34.), t("Найти", "Search"), false)
                || (search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                reload = true
            }
            for (i, name) in [
                t("В тренде", "Trending"),
                t("Новые", "Newest"),
                t("По подпискам", "Subscribers"),
            ]
            .iter()
            .enumerate()
            {
                if btn(
                    ui,
                    rect(586. + i as f32 * 126., 155., 120., 34.),
                    name,
                    b.sort == i,
                ) {
                    b.sort = i;
                    reload = true
                }
            }
            if reload {
                b.page = 1;
                b.refresh = true;
            }
        } else {
            text(ui, 56., 174., "Crosshair X  ·  Steam", 22., WHITE);
            if btn(
                ui,
                rect(260., 157., 110., 34.),
                t("Обновить", "Refresh"),
                false,
            ) {
                b.refresh = true;
            }
        }
        let modio = !local;
        if modio
            && btn(
                ui,
                rect(700. + dx, 197., 126., 29.),
                t("Обновить", "Reload"),
                false,
            )
        {
            b.web = None;
            b.refresh = true;
            b.page = 1;
        }
        if modio && btn(ui, rect(836. + dx, 197., 126., 29.), "mod.io", false) {
            open(web::URL)
        }
        if b.refresh {
            b.load(local, self.hwnd)
        }
        if let Some(w) = &mut b.web {
            w.poll()
        }
        b.poll(ui);
        let left = if local { 56. } else { 262. };
        let width = 958. + dx - left;
        let status = if local {
            format!("{}  ·  {}", t("Установлено", "Installed"), b.count)
        } else {
            format!(
                "{}  ·  {}    {}   {}",
                t("Найдено", "Results"),
                b.count,
                b.style,
                b.game
            )
        };
        text(ui, left, 212., &status, 14., MUTED);
        let x = left + width / 2. - 200.;
        let y = 652. + dy;
        let pages = b.pages.max(1);
        let mut target = b.page;
        if b.page > 1 {
            if btn(ui, rect(x, y, 42., 34.), "<<", false) {
                target = 1
            }
            if btn(ui, rect(x + 48., y, 48., 34.), "<", false) {
                target = b.page - 1
            }
        }
        let edit = ui.place(
            rect(x + 110., y, 75., 34.),
            TextEdit::singleline(&mut b.jump)
                .id_salt("catalog_jump")
                .char_limit(6)
                .horizontal_align(Align::Center),
        );
        if edit.lost_focus() && target == b.page {
            target = b.jump.parse::<usize>().unwrap_or(b.page).clamp(1, pages);
            b.jump = target.to_string();
        }
        text(ui, x + 200., y + 17., &format!("/ {pages}"), 16., WHITE);
        if b.page < pages {
            if btn(ui, rect(x + 296., y, 48., 34.), ">", false) {
                target = b.page + 1
            }
            if btn(ui, rect(x + 350., y, 42., 34.), ">>", false) {
                target = pages
            }
        }
        if target != b.page {
            b.page = target;
            b.load(local, self.hwnd)
        }
        let mut action = None;
        if b.items.is_empty() {
            let message = if b.failed && modio {
                t(
                    "Каталог mod.io недоступен. Проверьте сеть и WebView2.",
                    "mod.io unavailable. Check connection and WebView2.",
                )
            } else if b.rx.is_some() {
                t("Загрузка…", "Loading…")
            } else if local {
                t(
                    "В Crosshair X и Steam нет локальных прицелов.",
                    "No local crosshairs found in Crosshair X or Steam.",
                )
            } else {
                t("Ничего не найдено", "No matches")
            };
            center(
                ui,
                rect(left, 410. + dy / 2., width, 40.),
                message,
                16.,
                WHITE,
            );
            return;
        }
        let mut download = None;
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect(left, 236., width, 403. + dy)));
        let cols = ((width - 14.) / 210.).floor() as usize;
        let pitch = (width - 14.) / cols as f32;
        let w = pitch - 10.;
        child.spacing_mut().item_spacing.y = 10.;
        ScrollArea::vertical()
            .id_salt((
                "catalog", local, modio, b.page, b.game, b.style, b.sort, &b.query,
            ))
            .show_rows(&mut child, 180., b.items.len().div_ceil(cols), |u, rows| {
                for row in rows {
                    let (strip, _) = u.allocate_exact_size(vec2(width - 25., 180.), Sense::hover());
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
                            center(
                                u,
                                area,
                                &if modio {
                                    "mod.io".into()
                                } else {
                                    item.id.to_string()
                                },
                                14.,
                                MUTED,
                            );
                        }
                        if hit(u, area).clicked() {
                            if modio {
                                open(&format!("{}/{}", web::URL, item.slug))
                            } else if let Source::Steam(id) = item.id {
                                open(&format!("{DETAILS}{id}"))
                            } else if let Some(path) = b.local.get(&item.id) {
                                action = Some((item.id, path.clone()));
                            }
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
                        u.interact(title, u.id().with((item.id, &item.slug)), Sense::hover())
                            .on_hover_text(&item.name);
                        if modio {
                            let busy = b.download.as_ref().is_some_and(|job| job.slug == item.slug);
                            if btn(
                                u,
                                rect(x + 8., y + 138., w - 16., 34.),
                                if busy {
                                    t("Загрузка…", "Downloading…")
                                } else {
                                    t("Скачать", "Download")
                                },
                                b.download.is_none(),
                            ) && b.download.is_none()
                            {
                                download = Some((item.slug.clone(), item.name.clone()));
                            }
                            continue;
                        }
                        if let Some(path) = b.local.get(&item.id)
                            && btn(
                                u,
                                rect(x + 8., y + 138., w - 16., 34.),
                                t("+  Добавить", "+  Add"),
                                true,
                            )
                        {
                            action = Some((item.id, path.clone()));
                        }
                    }
                }
            });
        if let Some((slug, name)) = download {
            b.download = web::Download::new(self.hwnd, slug, name);
            self.notice = if b.download.is_some() {
                t("Скачиваем прицел с mod.io…", "Downloading from mod.io…")
            } else {
                t("WebView2 недоступен", "WebView2 unavailable")
            }
            .into();
            ui.ctx().request_repaint();
        }
        if let Some((id, path)) = action {
            let lock = path.parent().and_then(|d| presets::lock_dir(d).ok());
            if lock.is_some()
                && regular(&path)
                && let Some(mut batch) = presets::import(&path)
            {
                for (name, _) in batch.iter_mut().flatten() {
                    if name == "Imported"
                        || name.eq_ignore_ascii_case("crosshairImage")
                        || name.eq_ignore_ascii_case("preview")
                    {
                        *name = id.to_string();
                    }
                }
                self.import_batch(&path, batch);
                self.added(now);
            } else {
                self.notice = t(
                    "Не удалось прочитать прицел. Обновите список.",
                    "Cannot read item. Refresh the list.",
                )
                .into()
            }
        }
    }

    fn added(&mut self, now: f64) {
        if self.tab == 0
            && let Some(entry) = &self.document.active
        {
            self.workshop.toast = Some((
                format!(
                    "{}   ·   {}",
                    l(
                        self.c.English,
                        "Прицел добавлен в «Пресеты»",
                        "Crosshair added to Presets"
                    ),
                    entry.Name
                ),
                now + 3.5,
            ));
        }
    }
}

#[test]
#[ignore = "Checks actual Crosshair X files on this computer"]
fn local_gallery() {
    let all = installed();
    println!("{} total", all.len());
    let mut count = 0;
    for (id, path) in all {
        if matches!(id, Source::Store(_)) {
            let (name, im) = store_preview(&path).unwrap_or_else(|| panic!("{id}"));
            println!("{id} {name} {}", im.width());
            assert!(im.pixels().any(|p| p[3] > 0));
            count += 1;
        }
    }
    assert!(count > 0);
}
