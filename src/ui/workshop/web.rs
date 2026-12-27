use super::*;
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use std::num::NonZeroIsize;
pub const URL: &str = "https://mod.io/g/crosshair-x/m";
struct Parent(NonZeroIsize);
impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // The parent HWND outlives the child and is destroyed on this same UI thread.
        Ok(unsafe {
            WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(self.0)))
        })
    }
}

use std::time::Instant;
struct Reader {
    view: wry::WebView,
    reply: Option<mpsc::Receiver<String>>,
    start: Instant,
    next: Instant,
}
impl Reader {
    fn new(hwnd: HWND, url: &str, offset: Option<usize>) -> Option<Self> {
        let parent = Parent(NonZeroIsize::new(hwnd as isize)?);
        let mut ctx = wry::WebContext::new(Some(data_dir().join("ModioWeb")));
        let mut builder = wry::WebViewBuilder::new_with_web_context(&mut ctx);
        if let Some(offset) = offset {
            builder = builder.with_initialization_script(
                include_str!("cards.js").replace("MIRA_OFFSET", &offset.to_string()),
            );
        }
        let view = builder
            // Off-screen readers must never take keyboard input from the editor.
            .with_focused(false)
            .with_visible(true)
            .with_bounds(wry::Rect {
                position: wry::dpi::PhysicalPosition::new(-1600, -1200).into(),
                size: wry::dpi::PhysicalSize::new(1320, 900).into(),
            })
            .with_navigation_handler(|url| url.starts_with("https://mod.io/g/crosshair-x/"))
            .with_download_started_handler(|_, _| false)
            .with_url(url)
            .build_as_child(&parent)
            .ok()?;
        let now = Instant::now();
        Some(Self {
            view,
            reply: None,
            start: now,
            next: now,
        })
    }
    fn poll(&mut self, js: &str) -> Result<Option<serde_json::Value>, ()> {
        if self.start.elapsed() > Duration::from_secs(22) {
            return Err(());
        }
        if let Some(rx) = &self.reply {
            match rx.try_recv() {
                Ok(s) => {
                    self.reply = None;
                    let v: serde_json::Value = serde_json::from_str(&s).map_err(|_| ())?;
                    return Ok((!v.is_null()).then_some(v));
                }
                Err(mpsc::TryRecvError::Disconnected) => return Err(()),
                _ => return Ok(None),
            }
        }
        if Instant::now() >= self.next {
            self.next = Instant::now() + Duration::from_millis(300);
            let (tx, rx) = mpsc::channel();
            self.view
                .evaluate_script_with_callback(js, move |s| {
                    let _ = tx.send(s);
                })
                .map_err(|_| ())?;
            self.reply = Some(rx);
        }
        Ok(None)
    }
}
pub struct Panel {
    reader: Reader,
    request: Option<(usize, mpsc::Sender<Event>)>,
}
impl Panel {
    pub fn start(
        slot: &mut Option<Self>,
        hwnd: HWND,
        query: &str,
        sort: usize,
        tags: [&str; 2],
        page: usize,
        tx: mpsc::Sender<Event>,
    ) -> bool {
        let tags = tags
            .iter()
            .filter(|s| !s.is_empty())
            .map(|s| encoded(s))
            .collect::<Vec<_>>()
            .join(",");
        let url = format!(
            "{URL}?_limit=30&revenue_type=3&_q={}&tags={}&_sort={}",
            encoded(query),
            tags,
            ["-popular", "-date_live", "-subscribers_total"][sort]
        );
        let page = page.max(1);
        let Some(reader) = Reader::new(hwnd, &url, Some((page - 1) * 30)) else {
            return false;
        };
        *slot = Some(Self {
            reader,
            request: Some((page, tx)),
        });
        true
    }
    pub fn poll(&mut self) {
        let Some((page, _)) = &self.request else {
            return;
        };
        let offset = (*page - 1) * 30;
        let result = self.reader.poll("window.miraPage || null");
        if let Ok(None) = result {
            return;
        }
        let (_, tx) = self.request.take().unwrap();
        let items = result
            .ok()
            .flatten()
            .filter(|v| v["offset"].as_u64() == Some(offset as u64))
            .and_then(parse);
        std::thread::spawn(move || super::previews(tx, Local::new(), items));
    }
}
fn parse(v: serde_json::Value) -> Option<Page> {
    let count = v["count"].as_u64()?.min(1_000_000) as usize;
    let mut items = vec![];
    for row in v["rows"].as_array()?.iter().take(30) {
        let slug = row[0].as_str()?;
        if slug.is_empty()
            || slug.len() > 200
            || !slug
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        {
            continue;
        }
        let url = row[2]
            .as_str()
            .filter(|s| s.starts_with("https://thumb.modcdn.io/mods/") && s.len() < 1024)
            .unwrap_or_default()
            .into();
        let name = row[1]
            .as_str()?
            .chars()
            .filter(|c| !c.is_control())
            .take(128)
            .collect();
        items.push(Item {
            slug: slug.into(),
            name,
            url,
            id: Source::Online,
            thumb: None,
        });
    }
    if count > 0 && items.is_empty() {
        return None;
    }
    Some(Page {
        items,
        count,
        pages: count.div_ceil(30).max(1),
    })
}

pub struct Download {
    reader: Option<Reader>,
    result: Option<mpsc::Receiver<Option<crate::import::Batch>>>,
    pub slug: String,
    pub name: String,
}
impl Download {
    pub fn new(hwnd: HWND, slug: String, name: String) -> Option<Self> {
        Some(Self {
            reader: Some(Reader::new(hwnd, &format!("{URL}/{slug}"), None)?),
            slug,
            name,
            result: None,
        })
    }
    pub fn poll(&mut self) -> Result<Option<crate::import::Batch>, ()> {
        if let Some(reader) = &mut self.reader {
            let Some(value)=reader.poll(r#"(()=>{if(location.origin!=='https://mod.io')return null;return [...document.links].find(a=>/^https:\/\/g-11309\.modapi\.io\/v1\/games\/11309\/mods\/\d+\/files\/\d+\/download$/.test(a.href))?.href||null})()"#)? else{return Ok(None)};
            let url = value.as_str().ok_or(())?.to_owned();
            let rest = url
                .strip_prefix("https://g-11309.modapi.io/v1/games/11309/mods/")
                .ok_or(())?;
            let (m, f) = rest
                .strip_suffix("/download")
                .and_then(|s| s.split_once("/files/"))
                .ok_or(())?;
            m.parse::<u64>().map_err(|_| ())?;
            f.parse::<u64>().map_err(|_| ())?;
            self.reader = None;
            let (tx, rx) = mpsc::channel();
            self.result = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(fetch_package(&url));
            });
        }
        match self.result.as_ref().ok_or(())?.try_recv() {
            Ok(Some(batch)) => Ok(Some(batch)),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            _ => Err(()),
        }
    }
}
fn fetch_package(url: &str) -> Option<crate::import::Batch> {
    let curl = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32/curl.exe");
    let mut child = Command::new(curl)
        .creation_flags(0x08000000)
        .args([
            "-q",
            "-gfsL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "4",
            "--max-time",
            "30",
            "--max-filesize",
            "16777216",
            "--",
            url,
        ])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .ok()?;
    let mut data = vec![];
    let read = child.stdout.take()?.take(16777217).read_to_end(&mut data);
    if !child.wait().ok()?.success()
        || read.is_err()
        || data.len() > 16777216
        || !data.starts_with(b"PK")
    {
        return None;
    }
    crate::import::package(&data)
}
#[test]
#[ignore = "Requires WebView2 and internet"]
fn modio_window() {
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            0,
            0,
            1024,
            768,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        assert!(!h.is_null());
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
        SetFocus(h);
        assert_eq!(GetFocus(), h);
        let mut last = 0;
        for requested in [15, 0, 10] {
            let number = if requested == 0 { last } else { requested };
            let start = Instant::now();
            let (tx, rx) = mpsc::channel();
            let mut panel = None;
            assert!(Panel::start(&mut panel, h, "", 0, ["", ""], number, tx));
            assert_eq!(GetFocus(), h, "catalog stole keyboard focus");
            let mut job = (number == 15)
                .then(|| Download::new(h, "mrsavage".into(), "MrSavage".into()).unwrap());
            let mut downloaded = job.is_none();
            let mut listed = false;

            let mut msg = std::mem::zeroed();
            while start.elapsed() < Duration::from_secs(35) {
                assert_eq!(GetFocus(), h, "background web content stole keyboard focus");
                panel.as_mut().unwrap().poll();
                if let Ok(Event::List(_, page)) = rx.try_recv() {
                    let p = page.unwrap();
                    println!(
                        "p{number}: {} / {} first={} preview={} {:?}",
                        p.items.len(),
                        p.count,
                        p.items[0].slug,
                        p.items[0].url,
                        start.elapsed()
                    );
                    last = p.pages;
                    assert_eq!(p.items.len(), (p.count - (number - 1) * 30).min(30));
                    assert!(!p.items[0].url.is_empty());
                    listed = true;
                }
                if !downloaded && let Some(batch) = job.as_mut().unwrap().poll().unwrap() {
                    assert!(batch[0].is_some());
                    println!("downloaded");
                    downloaded = true;
                }
                if listed && downloaded {
                    break;
                }
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(listed && downloaded);
            drop(job);
            drop(panel);
            assert_eq!(GetFocus(), h);
        }
        DestroyWindow(h);
    }
}
