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
    pages: usize,
    count: usize,
    sort: usize,
    jump: String,
    style: &'static str,
    game: &'static str,
    modio: bool,
    web: Option<web::Panel>,
    download: Option<web::Download>,
    toast: Option<(String, f64)>,
    titles: BTreeMap<u64, String>,
    watch: Option<(u64, String, std::time::Instant)>,
    next_check: f64,
    steam_log: Option<(PathBuf, u64)>,
    ready: Option<(u64, PathBuf)>,
    query: String,
    pub(super) page: usize,
    local: Local,
    items: Vec<Item>,
    pub(super) rx: Option<mpsc::Receiver<Event>>,
    failed: bool,
}
pub(super) struct Item {
    slug: String,
    id: u64,
    name: String,
    url: String,
    file_size: usize,
    image: Option<Vec<u8>>,
    thumb: Option<TextureHandle>,
}
pub(super) enum Event {
    List(Local, Option<Page>),
    Preview(usize, ColorImage, Option<Vec<u8>>),
}

fn steam_log() -> Option<(PathBuf, u64)> {
    let root: String = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Valve\Steam")
        .ok()?
        .get_value("SteamPath")
        .ok()?;
    let path = PathBuf::from(root).join("logs/workshop_log.txt");
    let offset = std::fs::metadata(&path).ok()?.len();
    Some((path, offset))
}
fn steam_failure(log: Option<&(PathBuf, u64)>, id: u64) -> Option<String> {
    use std::io::{Seek, SeekFrom};
    let (path, offset) = log?;
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start((*offset).max(len.saturating_sub(65536))))
        .ok()?;
    let mut buf = Vec::new();
    file.take(65536).read_to_end(&mut buf).ok()?;
    let key = format!("[AppID 1366800] Download item {id} result : ");
    let lines = String::from_utf8_lossy(&buf);
    let result = lines
        .lines()
        .rev()
        .find_map(|s| s.split_once(&key))?
        .1
        .trim();
    (result != "OK").then(|| result.chars().take(80).collect())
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
                if let Some(path) = source_file(&dir) {
                    files.insert(id, path);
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
            || ["png", "jpg", "jpeg", "bmp", "webp", "gif"].contains(&name.rsplit('.').next()?)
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
    launch(url);
}
fn launch(url: &str) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let steam = format!("steam://openurl/{url}");
    for target in [
        if url.starts_with("https://steamcommunity.com/") {
            steam.as_str()
        } else {
            url
        },
        url,
    ] {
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
                return true;
            }
        }
    }
    false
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
fn catalog(html: &str) -> Option<Page> {
    use serde_json::Value;
    let raw = html
        .split_once("id=\"valve-ssr-data\"")?
        .1
        .split_once('>')?
        .1
        .split_once("</script>")?
        .0;
    let data: Value = serde_json::from_str(raw).ok()?;
    let queries: Value = serde_json::from_str(data["renderContext"]["queryData"].as_str()?).ok()?;
    let page = queries["queries"]
        .as_array()?
        .iter()
        .map(|q| &q["state"]["data"])
        .find(|d| d["current_page"].is_number() && d["results"].is_array())?;
    let mut items = vec![];
    for row in page["results"].as_array()?.iter().take(30) {
        if row["consumer_appid"] != 1366800 || row["banned"] == true {
            continue;
        }
        let Some(id) = row["publishedfileid"]
            .as_str()
            .and_then(|v| v.parse::<u64>().ok())
        else {
            continue;
        };
        let url = row["preview_url"]
            .as_str()
            .filter(|v| v.starts_with(CDN) && v.len() < 1024)
            .unwrap_or_default()
            .to_owned();
        let name = row["title"]
            .as_str()
            .unwrap_or("")
            .chars()
            .filter(|c| !c.is_control())
            .take(128)
            .collect();
        let file_size = row["file_size"]
            .as_str()
            .and_then(|v| v.parse().ok())
            .unwrap_or_default();
        items.push(Item {
            slug: String::new(),
            id,
            name,
            url,
            file_size,
            image: None,
            thumb: None,
        });
    }
    Some(Page {
        items,
        pages: page["total_pages"].as_u64()?.clamp(1, 100000) as _,
        count: page["total_count"].as_u64()? as _,
    })
}
fn encoded(s: &str) -> String {
    s.trim().bytes().map(|b| format!("%{b:02X}")).collect()
}
fn online(page: usize, query: &str, sort: usize, tags: [&str; 2]) -> Option<Page> {
    let mut url = format!(
        "{}&p={page}&searchtext={}",
        BROWSE.replace(
            "=trend",
            ["=trend", "=mostrecent", "=totaluniquesubscribers"][sort]
        ),
        encoded(query)
    );
    for tag in tags.into_iter().filter(|v| !v.is_empty()) {
        url.push_str(&format!("&requiredtags%5B%5D={}", encoded(tag)))
    }
    let bytes = fetch(&url)?;
    catalog(std::str::from_utf8(&bytes).ok()?)
}
fn previews(tx: mpsc::Sender<Event>, local: Local, items: Option<Page>) {
    let jobs: Vec<_> = items
        .iter()
        .flat_map(|p| &p.items)
        .map(|i| (i.url.clone(), local.get(&i.id).cloned(), i.file_size))
        .collect();
    if tx.send(Event::List(local, items)).is_err() {
        return;
    }
    std::thread::scope(|scope| {
        for n in 0..3 {
            let tx = &tx;
            let jobs = &jobs;
            scope.spawn(move || {
                for (i, (url, path, size)) in jobs.iter().enumerate().skip(n).step_by(3) {
                    let bytes = path
                        .as_deref()
                        .and_then(local_preview)
                        .or_else(|| (!url.is_empty()).then(|| fetch(url)).flatten());
                    if let Some(bytes) = bytes
                        && let Some(im) = crate::import::thumbnail(&bytes)
                    {
                        let source = (path.is_none()
                            && *size == bytes.len()
                            && bytes.len() <= 1024 * 1024
                            && im.pixels().any(|p| p[3] == 0))
                        .then_some(bytes);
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
                        if tx.send(Event::Preview(i, color, source)).is_err() {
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
        if self.modio && !local_only {
            if !web::Panel::start(&mut self.web, hwnd, &query, sort, tags, page, tx) {
                self.failed = true;
                self.rx = None;
            }
            return;
        }
        std::thread::spawn(move || {
            let local = installed();
            let items = if local_only {
                Some(Page {
                    count: local.len(),
                    pages: local.len().div_ceil(30).max(1),
                    items: local
                        .keys()
                        .skip((page - 1) * 30)
                        .take(30)
                        .map(|&id| Item {
                            slug: String::new(),
                            id,
                            name: format!("Steam {id}"),
                            url: String::new(),
                            file_size: 0,
                            image: None,
                            thumb: None,
                        })
                        .collect(),
                })
            } else {
                online(page, &query, sort, tags)
            };
            previews(tx, local, items);
        });
    }
    fn poll(&mut self, ui: &Ui) {
        while let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(Event::List(local, items)) => {
                    self.local = local;
                    self.failed = items.is_none();
                    if let Some(page) = items {
                        self.pages = page.pages;
                        self.count = page.count;
                        self.items = page.items;
                        for i in &mut self.items {
                            if !i.slug.is_empty() {
                                continue;
                            }
                            if i.url.is_empty() {
                                if let Some(name) = self.titles.get(&i.id) {
                                    i.name = name.clone()
                                }
                            } else {
                                self.titles.insert(i.id, i.name.clone());
                            }
                        }
                    } else {
                        self.pages = 1;
                        self.count = 0;
                    }
                }
                Ok(Event::Preview(i, color, source)) => {
                    self.items[i].image = source;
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

impl Browser {
    pub(super) fn hide(&mut self) {
        self.items.clear();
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
fn safe_name(name: &str, id: u64) -> String {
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
        format!("Steam {id}")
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
                    let cleaned = safe_name(&display, 0);
                    if cleaned != "Steam 0" {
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
            text(ui, 52., 162., t("ИСТОЧНИК", "SOURCE"), 13., MUTED);
            for (i, label) in [t("Мастерская Steam", "Steam Workshop"), "mod.io"]
                .iter()
                .enumerate()
            {
                if btn(
                    ui,
                    rect(50., 180. + i as f32 * 39., 188., 34.),
                    label,
                    b.modio == (i == 1),
                ) && b.modio != (i == 1)
                {
                    b.modio = i == 1;
                    b.refresh = true;
                    b.page = 1;
                    b.rx = None;
                    b.hide();
                    b.game = "";
                    b.style = "";
                    b.pages = 1;
                    b.count = 0;
                    self.notice.clear();
                }
            }
            let mut side =
                ui.new_child(UiBuilder::new().max_rect(rect(50., 267., 191., 373. + dy)));
            ScrollArea::vertical()
                .id_salt("steam-tags")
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
            text(ui, 56., 174., "Steam Workshop", 22., WHITE);
            if btn(
                ui,
                rect(260., 157., 110., 34.),
                t("Обновить", "Refresh"),
                false,
            ) {
                b.refresh = true;
            }
            if btn(
                ui,
                rect(380., 157., 155., 34.),
                t("Загрузки Steam", "Downloads"),
                false,
            ) {
                open("steam://open/downloads")
            }
        }
        let modio = b.modio && !local;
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
        if let Some((id, name, start)) = b.watch.clone() {
            if now >= b.next_check {
                b.next_check = now + 3.;
                if let Some(path) = installed().remove(&id) {
                    b.ready = Some((id, path));
                    b.watch = None;
                    if !modio {
                        b.load(local, self.hwnd);
                    }
                    self.notice = format!(
                        "{} · {}",
                        name,
                        t("Загружено в Steam", "Downloaded by Steam")
                    );
                } else if let Some(error) = steam_failure(b.steam_log.as_ref(), id) {
                    b.watch = None;
                    self.notice = format!(
                        "{} · {error}",
                        t("Steam не загрузил прицел", "Steam download failed")
                    );
                } else if start.elapsed().as_secs() > 75 {
                    b.watch = None;
                    self.notice = t(
                        "Файл ещё не найден. Проверьте загрузки Steam.",
                        "File not found yet. Check Steam downloads.",
                    )
                    .into();
                }
            }
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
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
        if !modio && let Some((_, name, _)) = &b.watch {
            text(
                ui,
                left + 235.,
                212.,
                &format!(
                    "{} · {}",
                    name.chars().take(20).collect::<String>(),
                    t("Ожидаем файл Steam…", "Waiting for Steam…")
                ),
                14.,
                MINT,
            );
        }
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
                .char_limit(6)
                .horizontal_align(Align::Center),
        );
        if edit.lost_focus() {
            target = b.jump.parse::<usize>().unwrap_or(b.page).clamp(1, pages);
            b.jump = target.to_string();
        }
        text(ui, x + 200., y + 17., &format!("/ {pages}"), 16., WHITE);
        if b.page < pages {
            if btn(ui, rect(x + 296., y, 48., 34.), ">", false) {
                target = b.page + 1
            }
            if !modio && btn(ui, rect(x + 350., y, 42., 34.), ">>", false) {
                target = pages
            }
        }
        if modio {
            target = target.min(b.page + 1);
            if edit.lost_focus() {
                b.jump = target.to_string();
            }
        }
        if target != b.page {
            b.page = target;
            b.load(local, self.hwnd)
        }
        let mut action = None;
        if !modio
            && b.ready.is_some()
            && btn(
                ui,
                rect(766. + dx, 195., 191., 33.),
                t("+ Добавить из Steam", "+ Add from Steam"),
                true,
            )
        {
            action = b.ready.take();
        }
        if action.is_none() && b.items.is_empty() {
            let message = if b.failed && modio {
                t(
                    "Каталог mod.io недоступен. Проверьте сеть и WebView2.",
                    "mod.io unavailable. Check connection and WebView2.",
                )
            } else if b.failed {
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
                rect(left, 410. + dy / 2., width, 40.),
                message,
                16.,
                WHITE,
            );
            return;
        }
        let mut image_action = None;
        let mut download = None;
        let mut steam = None;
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
                                    format!("#{}", item.id)
                                },
                                14.,
                                MUTED,
                            );
                        }
                        if hit(u, area).clicked() {
                            if modio {
                                open(&format!("{}/{}", web::URL, item.slug))
                            } else {
                                open(&format!("{DETAILS}{}", item.id))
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
                        let path = b.local.get(&item.id);
                        let split = path.is_none() && item.image.is_some();
                        let bw = if split { (w - 22.) / 2. } else { w - 16. };
                        if split
                            && btn(
                                u,
                                rect(x + 14. + bw, y + 138., bw, 34.),
                                t("Как фото", "As image"),
                                true,
                            )
                        {
                            image_action =
                                Some((safe_name(&item.name, item.id), item.image.clone().unwrap()));
                        }
                        if btn(
                            u,
                            rect(x + 8., y + 138., bw, 34.),
                            if path.is_some() {
                                t("+  Добавить", "+  Add")
                            } else {
                                if split {
                                    t("Скачать", "Download")
                                } else {
                                    t("Скачать · Steam", "Download · Steam")
                                }
                            },
                            path.is_some(),
                        ) {
                            if let Some(path) = path {
                                action = Some((item.id, path.clone()))
                            } else {
                                steam = Some((item.id, item.name.clone()));
                            }
                        }
                    }
                }
            });
        if let Some((id, name)) = steam {
            b.steam_log = steam_log();
            b.ready = None;
            let copied = win::copy_workshop_command(self.hwnd, id);
            if launch("steam://open/console") {
                self.notice = if copied {
                    t(
                        "Команда скопирована. В консоли Steam нажмите Ctrl+V и Enter.",
                        "Command copied. Press Ctrl+V and Enter in Steam Console.",
                    )
                    .into()
                } else {
                    format!(
                        "{}  download_item 1366800 {id}",
                        t("Введите в консоли Steam", "Enter in Steam Console")
                    )
                };
                b.watch = Some((id, name, std::time::Instant::now()));
                b.next_check = now + 1.;
            } else {
                self.notice = t(
                    "Не удалось открыть консоль Steam",
                    "Could not open Steam Console",
                )
                .into();
            }
            ui.ctx().request_repaint();
        }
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
        if let Some((name, bytes)) = image_action {
            if let Some(mut style) = crate::import::media::standalone(&bytes) {
                style.Layers[0].size = style.Layers[0].size.min(48);
                self.import_batch(
                    std::path::Path::new("steam.webp"),
                    vec![Some((name, style))],
                );
                self.added(now);
            } else {
                self.notice = t("Не удалось импортировать картинку", "Cannot import image").into();
            }
            return;
        }
        if let Some((id, path)) = action {
            if b.ready.as_ref().is_some_and(|(ready, _)| *ready == id) {
                b.ready = None;
            }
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
                        *name = safe_name(
                            b.titles.get(&id).map(String::as_str).unwrap_or_default(),
                            id,
                        )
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_page_without_preview_keeps_server_page_count() {
        use serde_json::json;
        let queries = json!({"queries":[{"state":{"data":{"current_page":2,"total_pages":9,"total_count":251,"results":[{"publishedfileid":"7","consumer_appid":1366800,"title":"Test","preview_url":"https://invalid.example/a"}]}}}]});
        let data = json!({"renderContext":{"queryData":queries.to_string()}});
        let page = catalog(&format!(r#"<script id="valve-ssr-data">{data}</script>"#)).unwrap();
        assert_eq!(page.pages, 9);
        assert_eq!(page.items.len(), 1);
        assert!(page.items[0].url.is_empty());
    }
    #[test]
    fn download_result_matches_only_new_lines_for_item() {
        let path = std::env::temp_dir().join(format!("mira-log-{}.txt", std::process::id()));
        let old = "[AppID 1366800] Download item 7 result : Failure\n";
        std::fs::write(
            &path,
            format!("{old}[AppID 1366800] Download item 8 result : Access Denied\n"),
        )
        .unwrap();
        let log = (path.clone(), old.len() as u64);
        assert_eq!(steam_failure(Some(&log), 7), None);
        assert_eq!(
            steam_failure(Some(&log), 8).as_deref(),
            Some("Access Denied")
        );
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn names_and_tags() {
        assert_eq!(safe_name("../", 0), "Steam 0");
        assert_eq!(safe_name("SPRITE", 1), "SPRITE");
        assert_eq!(encoded("A B"), "%41%20%42");
    }
    #[test]
    #[ignore = "Live Steam catalog"]
    fn live_workshop() {
        for n in [1, 2, 3, 10] {
            let result = online(n, "", 0, ["", ""]).unwrap();
            println!(
                "{} of {} count {} items {}",
                n,
                result.pages,
                result.count,
                result.items.len()
            );
            assert!(result.pages > 10 && result.items.len() == 30);
            if n == 1 {
                assert!(crate::import::thumbnail(&fetch(&result.items[0].url).unwrap()).is_some())
            }
        }
        let filtered = online(3, "", 1, ["Funny", "Fortnite"]).unwrap();
        assert!(filtered.pages > 2 && filtered.count < 5000);
        assert!(!online(1, "dot", 2, ["", ""]).unwrap().items.is_empty());
        for p in installed().values() {
            assert!(presets::import(p).unwrap()[0].is_some())
        }
    }
}
