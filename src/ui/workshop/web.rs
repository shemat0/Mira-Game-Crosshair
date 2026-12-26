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
pub struct Panel {
    pub view: wry::WebView,
    pub done: mpsc::Receiver<Option<PathBuf>>,
    pub pending: Option<PathBuf>,
    last: Option<Rect>,
}
impl Panel {
    pub fn new(hwnd: HWND) -> Option<Self> {
        let parent = Parent(NonZeroIsize::new(hwnd as isize)?);
        let mut ctx = wry::WebContext::new(Some(data_dir().join("ModioWeb")));
        let (tx, done) = mpsc::channel();
        let view = wry::WebViewBuilder::new_with_web_context(&mut ctx)
            .with_url(URL)
            .with_visible(false)
            .with_download_started_handler(|_, p| {
                p.extension().is_some_and(|x| {
                    x.eq_ignore_ascii_case("zip") || x.eq_ignore_ascii_case("json")
                })
            })
            .with_download_completed_handler(move |_, path, ok| {
                let _ = tx.send(path.filter(|_| ok));
            })
            .build_as_child(&parent)
            .ok()?;
        Some(Self {
            view,
            done,
            pending: None,
            last: None,
        })
    }
    pub fn layout(&mut self, ui: &Ui, r: Rect, show: bool) {
        let scale = ui.ctx().pixels_per_point();
        let bounds = Rect::from_min_size((r.min.to_vec2() * scale).to_pos2(), r.size() * scale);
        if !show {
            self.hide();
            return;
        }
        if self.last != Some(bounds) {
            let _ = self.view.set_bounds(wry::Rect {
                position: wry::dpi::PhysicalPosition::new(
                    bounds.left() as i32,
                    bounds.top() as i32,
                )
                .into(),
                size: wry::dpi::PhysicalSize::new(bounds.width() as u32, bounds.height() as u32)
                    .into(),
            });
            let _ = self
                .view
                .zoom((bounds.width() / 1040.).clamp(0.55, 1.) as f64);
            let _ = self.view.set_visible(true);
            self.last = Some(bounds);
        }
    }
    pub fn hide(&mut self) {
        if self.last.take().is_some() {
            let _ = self.view.set_visible(false);
        }
    }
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
        let panel = Panel::new(h).expect("WebView2");
        panel.view.set_visible(true).unwrap();
        let start = std::time::Instant::now();
        let mut msg = std::mem::zeroed();
        while start.elapsed() < Duration::from_secs(8) {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let url = panel.view.url().unwrap();
        println!("{url}");
        assert!(url.starts_with("https://mod.io/g/crosshair-x"));
        drop(panel);
        DestroyWindow(h);
    }
}
