#![allow(unsafe_op_in_unsafe_fn)]
use crate::{
    model::Config,
    ui::{App, chrome::Command},
};
use egui::{Event, Key, Modifiers, RawInput, pos2, vec2};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{Controls::Dialogs::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

use windows_sys::Win32::UI::Input as raw;

unsafe fn watch_mouse(h: HWND, enable: bool) -> bool {
    let device = raw::RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 2,
        dwFlags: if enable {
            raw::RIDEV_INPUTSINK | raw::RIDEV_DEVNOTIFY
        } else {
            raw::RIDEV_REMOVE
        },
        hwndTarget: if enable { h } else { null_mut() },
    };
    raw::RegisterRawInputDevices(&device, 1, size_of::<raw::RAWINPUTDEVICE>() as u32) != 0
}
fn mouse_edges(mut buttons: u8, flags: u16) -> u8 {
    // RI_MOUSE_* pairs are ordered left, right, middle, X1, X2.
    for (i, key) in [1, 2, 4, 5, 6].into_iter().enumerate() {
        if flags & (1 << (2 * i)) != 0 {
            buttons |= 1 << key;
        }
        if flags & (2 << (2 * i)) != 0 {
            buttons &= !(1 << key);
        }
    }
    buttons
}
// Raw reports can miss an up edge across Alt+Tab. Keep raw-only input for
// games where the async state never goes down, but never carry it to another window.
#[derive(Default)]
struct MouseHold {
    owner: usize,
    confirmed: u8,
}
impl MouseHold {
    fn reconcile(&mut self, foreground: usize, buttons: u8, down: impl Fn(i32) -> bool) -> u8 {
        if self.owner != foreground {
            self.owner = foreground;
            self.confirmed = 0;
            return 0;
        }
        let mut current = buttons;
        self.confirmed &= buttons;
        for key in [1, 2, 4, 5, 6] {
            let bit = 1 << key;
            if buttons & bit == 0 {
                continue;
            }
            if down(key) {
                self.confirmed |= bit;
            } else if self.confirmed & bit != 0 {
                current &= !bit;
            }
        }
        self.confirmed &= current;
        current
    }
}
#[test]
fn release_after_alt_tab_and_missing_raw_up() {
    let mut m = MouseHold::default();
    let mut b = m.reconcile(5, 0, |_| false);
    b = mouse_edges(b, 4);
    assert_eq!(m.reconcile(5, b, |_| false), 4);
    assert_eq!(m.reconcile(6, b, |_| true), 0);
    assert_eq!(m.reconcile(6, 0, |_| false), 0);
    assert_eq!(m.reconcile(6, 6, |_| true), 6);
    assert_eq!(m.reconcile(6, 6, |k| k == 1), 2);
}
unsafe fn raw_mouse(l: LPARAM, buttons: u8) -> u8 {
    let mut packet: raw::RAWINPUT = zeroed();
    let mut len = size_of::<raw::RAWINPUT>() as u32;
    let read = raw::GetRawInputData(
        l as _,
        raw::RID_INPUT,
        (&mut packet as *mut raw::RAWINPUT).cast(),
        &mut len,
        size_of::<raw::RAWINPUTHEADER>() as u32,
    );
    if read != u32::MAX
        && read as usize >= size_of::<raw::RAWINPUTHEADER>() + size_of::<raw::RAWMOUSE>()
        && packet.header.dwType == raw::RIM_TYPEMOUSE
    {
        return mouse_edges(buttons, packet.data.mouse.Anonymous.Anonymous.usButtonFlags);
    }
    buttons
}
#[test]
fn raw_mouse_holds_survive_motion_and_release_independently() {
    let both = mouse_edges(0, 5);
    assert_eq!(both, 6);
    assert_eq!(mouse_edges(both, 0), both);
    assert_eq!(mouse_edges(both, 8), 2);
    assert_eq!(mouse_edges(2, 2), 0);
    assert_eq!(mouse_edges(0, 0x400), 0);
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn error(msg: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(msg).as_ptr(),
            wide("Crosshair Mira").as_ptr(),
            MB_OK | MB_ICONWARNING,
        );
    }
}
pub fn startup() -> i32 {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let Ok(k) = key.open_subkey(RUN_KEY) else {
        return 0;
    };
    let line: String = k.get_value("Crosshair Mira").unwrap_or_default();
    for n in [1, 2] {
        if command(n).is_ok_and(|s| s.eq_ignore_ascii_case(&line)) {
            return n;
        }
    }
    0
}
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
fn command(n: i32) -> std::io::Result<String> {
    let cmd = format!(
        "\"{}\" --startup{}",
        std::env::current_exe()?.display(),
        if n == 2 { " --hidden" } else { "" }
    );
    if cmd.encode_utf16().count() > 260 {
        return Err(std::io::Error::other("Path too long"));
    }
    Ok(cmd)
}
pub fn set_startup(n: i32) -> std::io::Result<()> {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let (k, _) = key.create_subkey(RUN_KEY)?;
    if n == 0 {
        k.delete_value("Crosshair Mira")
    } else {
        k.set_value("Crosshair Mira", &command(n)?)
    }
}
pub fn pick(hwnd: HWND) -> Option<std::path::PathBuf> {
    choose_file(
        hwnd,
        "PNG, APNG, JPG, GIF, BMP, WebP\0*.png;*.apng;*.jpg;*.jpeg;*.gif;*.bmp;*.webp\0",
    )
}
pub fn pick_preset(hwnd: HWND) -> Option<std::path::PathBuf> {
    choose_file(
        hwnd,
        "Mira / Crosshair X\0*.mira;*.zip;*.json;*.png;*.apng;*.gif;*.jpg;*.jpeg;*.bmp;*.webp\0",
    )
}
pub fn export_path(hwnd: HWND, name: &str) -> Option<std::path::PathBuf> {
    #[cfg(test)]
    assert!(!hwnd.is_null(), "Unexpected native dialog in UI test");
    unsafe {
        let mut path = [0u16; 32768];
        let suggested = wide(&format!("{name}.mira"));
        path[..suggested.len()].copy_from_slice(&suggested);
        let filter = wide("Crosshair Mira\0*.mira\0");
        let ext = wide("mira");
        let mut of: OPENFILENAMEW = zeroed();
        of.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        of.hwndOwner = hwnd;
        of.lpstrFile = path.as_mut_ptr();
        of.nMaxFile = path.len() as _;
        of.lpstrFilter = filter.as_ptr();
        of.lpstrDefExt = ext.as_ptr();
        of.Flags = OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
        if GetSaveFileNameW(&mut of) == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&path[..path.iter().position(|&n| n == 0)?]).into())
    }
}
fn choose_file(hwnd: HWND, filters: &str) -> Option<std::path::PathBuf> {
    #[cfg(test)]
    assert!(!hwnd.is_null(), "Unexpected native dialog in UI test");
    unsafe {
        let mut path = [0u16; 32768];
        let filter = wide(filters);
        let mut of: OPENFILENAMEW = zeroed();
        of.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        of.hwndOwner = hwnd;
        of.lpstrFilter = filter.as_ptr();
        of.lpstrFile = path.as_mut_ptr();
        of.nMaxFile = path.len() as u32;
        of.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
        if GetOpenFileNameW(&mut of) == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&path[..path.iter().position(|&n| n == 0)?]).into())
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub primary: bool,
}
pub fn screens() -> Vec<Screen> {
    unsafe {
        unsafe extern "system" fn add(m: HMONITOR, _dc: HDC, _rect: *mut RECT, p: LPARAM) -> BOOL {
            let mut i: MONITORINFO = zeroed();
            i.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(m, &mut i) != 0 {
                let r = i.rcMonitor;
                (*(p as *mut Vec<Screen>)).push(Screen {
                    x: r.left,
                    y: r.top,
                    w: r.right - r.left,
                    h: r.bottom - r.top,
                    primary: i.dwFlags & 1 != 0,
                });
            }
            1
        }
        let mut v: Vec<Screen> = vec![];
        EnumDisplayMonitors(null_mut(), null(), Some(add), &mut v as *mut _ as isize);
        if v.is_empty() {
            v.push(Screen {
                x: 0,
                y: 0,
                w: GetSystemMetrics(SM_CXSCREEN),
                h: GetSystemMetrics(SM_CYSCREEN),
                primary: true,
            })
        }
        v.sort_by_key(|s| !s.primary);
        v
    }
}
pub fn bind(hwnd: HWND, old: i32, mods: i32, vk: i32) -> Option<i32> {
    unsafe {
        let id = if old == 1 { 2 } else { 1 };
        if RegisterHotKey(hwnd, id, mods as u32 | MOD_NOREPEAT, vk as u32) == 0 {
            return None;
        }
        if old != 0 {
            UnregisterHotKey(hwnd, old);
        }
        Some(id)
    }
}
pub fn key_name(vk: i32) -> String {
    if (112..=135).contains(&vk) {
        return format!("F{}", vk - 111);
    }
    if (48..=57).contains(&vk) || (65..=90).contains(&vk) {
        return (vk as u8 as char).to_string();
    }
    unsafe {
        let mut b = [0u16; 64];
        let n = GetKeyNameTextW(
            (MapVirtualKeyW(vk as u32, 0) << 16) as i32,
            b.as_mut_ptr(),
            64,
        );
        if n > 0 {
            String::from_utf16_lossy(&b[..n as usize])
        } else {
            format!("VK{vk}")
        }
    }
}
pub(crate) unsafe fn info(w: i32, h: i32) -> BITMAPINFO {
    let mut b: BITMAPINFO = zeroed();
    b.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    b.bmiHeader.biWidth = w;
    b.bmiHeader.biHeight = -h;
    b.bmiHeader.biPlanes = 1;
    b.bmiHeader.biBitCount = 32;
    b
}
unsafe fn overlay(hwnd: HWND, c: &Config, m: Screen, img: &tiny_skia::Pixmap, moving: bool) {
    let mut w = img.width() as i32;
    let mut h = img.height() as i32;
    if moving {
        w = w.max(64);
        h = h.max(64)
    }
    let dc = CreateCompatibleDC(null_mut());
    let mut ptr = null_mut();
    let bitmap = CreateDIBSection(dc, &info(w, h), DIB_RGB_COLORS, &mut ptr, null_mut(), 0);
    if bitmap.is_null() {
        DeleteDC(dc);
        return;
    }
    let old = SelectObject(dc, bitmap);
    let dst = std::slice::from_raw_parts_mut(ptr as *mut [u8; 4], (w * h) as usize);
    dst.fill([0; 4]);
    for (i, p) in img.data().chunks_exact(4).enumerate() {
        let x = i as i32 % img.width() as i32 + (w - img.width() as i32) / 2;
        let y = i as i32 / img.width() as i32 + (h - img.height() as i32) / 2;
        dst[(y * w + x) as usize] = [p[2], p[1], p[0], p[3]];
    }
    if moving {
        for y in -26..=26 {
            for x in -26..=26 {
                let r = x * x + y * y;
                let v = &mut dst[((y + h / 2) * w + x + w / 2) as usize];
                if (576..=676).contains(&r) {
                    *v = [186, 242, 94, 255]
                } else if r < 576 && v[3] == 0 {
                    *v = [0, 0, 0, 1]
                }
            }
        }
    }
    let dest = POINT {
        x: m.x + m.w / 2 + c.X - w / 2,
        y: m.y + m.h / 2 + c.Y - h / 2,
    };
    let blend = BLENDFUNCTION {
        BlendOp: 0,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: 1,
    };
    UpdateLayeredWindow(
        hwnd,
        null_mut(),
        &dest,
        &SIZE { cx: w, cy: h },
        dc,
        &POINT { x: 0, y: 0 },
        0,
        &blend,
        ULW_ALPHA,
    );
    SelectObject(dc, old);
    DeleteObject(bitmap);
    DeleteDC(dc);
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
    );
}
const CLOSE_REQUEST: u32 = WM_APP + 3;
const TRAY_EVENT: u32 = WM_APP + 4;
const SHELL_RESET: u32 = WM_APP + 5;
const TRAY_CALLBACK: u32 = WM_APP + 6;
static TASKBAR: std::sync::OnceLock<u32> = std::sync::OnceLock::new();

unsafe fn tray_icon(h: HWND, add: bool) -> bool {
    let mut icon: NOTIFYICONDATAW = zeroed();
    icon.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    icon.hWnd = h;
    icon.uID = 1;
    icon.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    icon.uCallbackMessage = TRAY_CALLBACK;
    icon.hIcon = LoadIconW(GetModuleHandleW(null()), 1usize as _);
    let tip = wide("Crosshair Mira");
    icon.szTip[..tip.len()].copy_from_slice(&tip);
    Shell_NotifyIconW(if add { NIM_ADD } else { NIM_DELETE }, &icon) != 0
}
unsafe fn tray_menu(h: HWND, english: bool) -> i32 {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return 0;
    }
    AppendMenuW(
        menu,
        MF_STRING,
        1,
        wide(if english {
            "Open Mira"
        } else {
            "Открыть Mira"
        })
        .as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING,
        2,
        wide(if english { "Exit" } else { "Выйти" }).as_ptr(),
    );
    let mut pos = zeroed();
    GetCursorPos(&mut pos);
    SetForegroundWindow(h);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pos.x,
        pos.y,
        0,
        h,
        null(),
    );
    DestroyMenu(menu);
    PostMessageW(h, WM_NULL, 0, 0);
    cmd
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        TRAY_CALLBACK => {
            PostMessageW(h, TRAY_EVENT, w, l);
            0
        }
        WM_CLOSE => {
            PostMessageW(h, CLOSE_REQUEST, 0, 0);
            0
        }
        WM_GETMINMAXINFO if GetWindowLongW(h, GWL_STYLE) as u32 & WS_SYSMENU != 0 => {
            let mut monitor: MONITORINFO = zeroed();
            monitor.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut monitor) != 0 {
                let info = &mut *(l as *mut MINMAXINFO);
                let work = monitor.rcWork;
                info.ptMaxPosition = POINT {
                    x: work.left - monitor.rcMonitor.left,
                    y: work.top - monitor.rcMonitor.top,
                };
                info.ptMaxSize = POINT {
                    x: work.right - work.left,
                    y: work.bottom - work.top,
                };
            }
            0
        }
        m if m != 0 && TASKBAR.get() == Some(&m) => {
            PostMessageW(h, SHELL_RESET, 0, 0);
            0
        }
        WM_KILLFOCUS | WM_CAPTURECHANGED => {
            PostMessageW(h, WM_APP + 1, 0, 0);
            DefWindowProcW(h, msg, w, l)
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            ValidateRect(h, null());
            0
        }
        WM_SIZE => {
            PostMessageW(h, WM_APP + 2, 0, 0);
            DefWindowProcW(h, msg, w, l)
        }
        WM_DISPLAYCHANGE | WM_EXITSIZEMOVE => {
            PostMessageW(h, WM_APP, 0, 0);
            0
        }
        // The passive overlay shares the editor's window class. Never set its cursor.
        WM_NCHITTEST | WM_SETCURSOR
            if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0 =>
        {
            if msg == WM_NCHITTEST {
                HTTRANSPARENT as isize
            } else {
                1
            }
        }
        WM_SETCURSOR if l & 65535 == 1 => {
            SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
            1
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}
unsafe fn resize(h: HWND, choice: bool) -> f32 {
    let mut work: RECT = zeroed();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as _, 0);
    let (w, ht) = if choice { (450., 240.) } else { (1020., 804.) };
    let scale = (GetDpiForSystem() as f32 / 96.)
        .min((work.right - work.left - 20) as f32 / w)
        .min((work.bottom - work.top - 48) as f32 / ht)
        .max(0.5);
    let mut r = RECT {
        left: 0,
        top: 0,
        right: (w * scale).round() as i32,
        bottom: (ht * scale).round() as i32,
    };
    AdjustWindowRectEx(&mut r, GetWindowLongW(h, GWL_STYLE) as u32, 0, 0);
    let (ww, hh) = (r.right - r.left, r.bottom - r.top);
    SetWindowPos(
        h,
        null_mut(),
        (work.left + work.right - ww) / 2,
        (work.top + work.bottom - hh) / 2,
        ww,
        hh,
        SWP_NOZORDER | SWP_NOACTIVATE,
    );
    scale
}
unsafe fn modifiers() -> Modifiers {
    let ctrl = GetKeyState(17) < 0;
    Modifiers {
        ctrl,
        alt: GetKeyState(18) < 0,
        shift: GetKeyState(16) < 0,
        command: ctrl,
        mac_cmd: false,
    }
}
fn key(v: usize) -> Option<Key> {
    Some(match v {
        8 => Key::Backspace,
        9 => Key::Tab,
        13 => Key::Enter,
        27 => Key::Escape,
        32 => Key::Space,
        35 => Key::End,
        36 => Key::Home,
        37 => Key::ArrowLeft,
        38 => Key::ArrowUp,
        39 => Key::ArrowRight,
        40 => Key::ArrowDown,
        46 => Key::Delete,
        65 => Key::A,
        78 => Key::N,
        79 => Key::O,
        83 => Key::S,
        89 => Key::Y,
        90 => Key::Z,
        _ => return None,
    })
}
pub fn start(auto: bool, hidden: bool) {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        let instance = if cfg!(test) {
            "Local\\MiraCrosshairWindowTest"
        } else {
            "Local\\MiraCrosshairApp"
        };
        let mutex = CreateMutexW(null(), 0, wide(instance).as_ptr());
        if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            if !auto {
                let other = FindWindowW(
                    wide("CrosshairMiraRust").as_ptr(),
                    wide("Crosshair Mira • Beta").as_ptr(),
                );
                if !other.is_null() {
                    ShowWindowAsync(other, SW_RESTORE);
                    SetForegroundWindow(other);
                }
            }
            return;
        }
        let inst = GetModuleHandleW(null());
        let class = wide("CrosshairMiraRust");
        let mut wc: WNDCLASSW = zeroed();
        wc.hInstance = inst;
        wc.lpszClassName = class.as_ptr();
        wc.lpfnWndProc = Some(proc);
        wc.hIcon = LoadIconW(inst, 1usize as _);
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Crosshair Mira • Beta").as_ptr(),
            WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_CLIPCHILDREN,
            0,
            0,
            400,
            240,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        let os =
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let ov = CreateWindowExW(
            os,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if h.is_null() || ov.is_null() {
            error("Window creation failed");
            return;
        }
        let mut app = match App::new(h, auto, hidden) {
            Ok(a) => a,
            Err(e) => {
                error(&e);
                return;
            }
        };
        TASKBAR.get_or_init(|| RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
        let mut in_tray = false;
        let mut scale = resize(h, app.choice);
        let start = Instant::now();
        let mut backend = None;
        let mut events = vec![];
        let mut moving = false;
        let mut origin = None;
        let mut last: Option<Config> = None;
        let mut player = crate::motion::Player::default();
        let mut frames = crate::render::FrameCache::default();
        let mut ticking = false;
        let mut polling = false;
        let mut mouse_requested = false;
        let mut buttons = 0u8;
        let mut mouse_hold = MouseHold::default();
        let mut waiting = false;
        let mut frame_changed = false;
        let mut gif_revision = 0;
        let animation_clock = Instant::now();
        let bar_path = crate::gamebar::path();
        let mut bridge = None;
        let mut pinned = false;
        let mut label = String::new();
        let mut selected = None;
        SetTimer(h, 3, 750, None);
        let mut size = (0, 0);
        let mut pixels = vec![];
        let mut redraw = true;
        let mut mouse = pos2(0., 0.);
        let mut tracking = false;
        ShowWindow(
            h,
            if auto {
                SW_SHOWMINNOACTIVE
            } else if app.choice {
                SW_SHOW
            } else {
                SW_MAXIMIZE
            },
        );
        if auto && IsIconic(h) == 0 {
            ShowWindow(h, SW_SHOWMINNOACTIVE);
        }
        loop {
            if app.quit {
                break;
            }
            if in_tray && IsWindowVisible(h) != 0 {
                tray_icon(h, false);
                in_tray = false;
                redraw = true;
            }
            if redraw && !app.moving && !in_tray && IsIconic(h) == 0 {
                app.window.maximized = IsZoomed(h) != 0;
                let mut r: RECT = zeroed();
                GetClientRect(h, &mut r);
                let (width, height) = (r.right.max(1), r.bottom.max(1));
                let (base_w, base_h) = if app.choice {
                    (450., 240.)
                } else {
                    (1020., 804.)
                };
                let zoom = if app.choice { 100 } else { app.ui_zoom() };
                let old_scale = scale;
                scale = zoom as f32 / 100.
                    * (width as f32 / base_w)
                        .min(height as f32 / base_h)
                        .max(0.01);
                if scale != old_scale {
                    mouse = pos2(mouse.x * old_scale / scale, mouse.y * old_scale / scale);
                    events.push(Event::PointerMoved(mouse));
                }
                if size != (width, height) {
                    size = (width, height);
                    pixels.resize((width * height) as usize, [0u8; 4]);
                }
                let (ctx, renderer) = backend.get_or_insert_with(|| {
                    let ctx = egui::Context::default();
                    crate::ui::style(&ctx);
                    (ctx, EguiSoftwareRender::new(ColorFieldOrder::Bgra))
                });
                let mut input = RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(width as f32, height as f32) / scale,
                    )),
                    events: std::mem::take(&mut events),
                    time: Some(start.elapsed().as_secs_f64()),
                    modifiers: modifiers(),
                    focused: GetForegroundWindow() == h,
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                let choice = app.choice;
                let out = ctx.run_ui(input, |ui| app.show(ui));
                if !choice && zoom != app.ui_zoom() {
                    PostMessageW(h, WM_APP + 2, 0, 0);
                }
                if choice && !app.choice {
                    if IsZoomed(h) == 0 {
                        resize(h, false);
                        ShowWindow(h, SW_MAXIMIZE);
                    }
                    PostMessageW(h, WM_APP, 0, 0);
                }
                let primitives = ctx.tessellate(out.shapes, out.pixels_per_point);
                renderer.render(
                    &mut BufferMutRef::new(&mut pixels, width as usize, height as usize),
                    &primitives,
                    &out.textures_delta,
                    out.pixels_per_point,
                );
                let dc = GetDC(h);
                SetDIBitsToDevice(
                    dc,
                    0,
                    0,
                    width as u32,
                    height as u32,
                    0,
                    0,
                    0,
                    height as u32,
                    pixels.as_ptr() as _,
                    &info(width, height),
                    DIB_RGB_COLORS,
                );
                ReleaseDC(h, dc);
                let delay = out
                    .viewport_output
                    .get(&egui::ViewportId::ROOT)
                    .map(|v| v.repaint_delay.as_millis())
                    .unwrap_or(99999);
                KillTimer(h, 1);
                if delay < 5000 {
                    SetTimer(h, 1, delay.max(15) as u32, None);
                }
            } else if (in_tray || IsIconic(h) != 0) && backend.is_some() {
                app.free_ui();
                backend = None;
                pixels = Vec::new();
                size = (0, 0);
                events.clear();
                KillTimer(h, 1);
            }
            redraw = false;
            if app.quit {
                break;
            }
            if let Some(cmd) = app.window.command.take() {
                match cmd {
                    Command::Minimize => {
                        ShowWindow(h, SW_MINIMIZE);
                    }
                    Command::ToggleSize => {
                        ShowWindow(
                            h,
                            if IsZoomed(h) != 0 {
                                SW_RESTORE
                            } else {
                                SW_MAXIMIZE
                            },
                        );
                    }
                    Command::Drag => {
                        ReleaseCapture();
                        SendMessageW(
                            h,
                            WM_NCLBUTTONDOWN,
                            HTCAPTION as usize,
                            GetMessagePos() as isize,
                        );
                        events.push(Event::PointerButton {
                            pos: mouse,
                            button: egui::PointerButton::Primary,
                            pressed: false,
                            modifiers: modifiers(),
                        });
                        PostMessageW(h, WM_APP + 2, 0, 0);
                    }
                    Command::Tray => {
                        if !in_tray && tray_icon(h, true) {
                            app.save();
                            in_tray = true;
                            ShowWindow(h, SW_HIDE);
                            PostMessageW(h, WM_APP + 2, 0, 0);
                        } else if !in_tray {
                            app.c.CloseAction = crate::model::CloseAction::Ask;
                            error(if app.c.English {
                                "Cannot create the tray icon."
                            } else {
                                "Не удалось создать значок в трее."
                            });
                        }
                    }
                }
            }
            if moving != app.moving {
                moving = app.moving;
                origin = None;
                if !moving {
                    ShowWindow(h, SW_SHOW);
                    SetForegroundWindow(h);
                    InvalidateRect(h, null(), 0);
                }
                SetWindowLongW(
                    ov,
                    GWL_EXSTYLE,
                    if moving {
                        os & !(WS_EX_TRANSPARENT | WS_EX_NOACTIVATE)
                    } else {
                        os
                    } as i32,
                );
                last = None;
            }
            if !app.choice {
                let watch = app.mouse_bindings();
                if watch != mouse_requested {
                    watch_mouse(h, watch); // Async polling remains available if registration fails.
                    mouse_requested = watch;
                    buttons = 0;
                    mouse_hold = MouseHold {
                        owner: GetForegroundWindow() as usize,
                        confirmed: 0,
                    };
                }
                let need = app.needs_inputs();
                if need != polling {
                    polling = need;
                    if polling {
                        SetTimer(h, 5, 15, None);
                    } else {
                        KillTimer(h, 5);
                    }
                }
                app.clamp_position();
                let output = app.held.as_ref().unwrap_or(&app.c);
                if app.global_enabled() && app.hot == 0 && !app.tried {
                    app.tried = true;
                    app.hot = bind(h, 0, output.Mods, output.Vk).unwrap_or(0);
                }
                let gate = app.waiting_for_hold();
                let changed = last.as_ref() != Some(output) || gate != waiting;
                waiting = gate;
                if changed {
                    app.gifs
                        .sync(output, animation_clock.elapsed().as_secs_f64() * 1000.);
                }
                let animate = !moving
                    && output.Mode == 4
                    && ((output.Visible && !waiting)
                        || (!in_tray && IsIconic(h) == 0 && app.show_motion()))
                    && (app.gifs.running()
                        || output
                            .Layers
                            .iter()
                            .any(|l| l.visible && l.motion.trigger != 0));
                if animate != ticking {
                    ticking = animate;
                    if ticking {
                        SetTimer(h, 4, 15, None);
                    } else {
                        KillTimer(h, 4);
                        player = Default::default();
                        frames = Default::default();
                        app.phase = Default::default();
                        frame_changed = true;
                    }
                }
                if changed || frame_changed || gif_revision != app.gifs.revision {
                    gif_revision = app.gifs.revision;
                    frame_changed = false;
                    let m = app.monitor();

                    if let Some(name) = selected.take() {
                        label = name;
                    } else if changed && let Some(old) = last.as_ref() {
                        let mut prior = old.clone();
                        prior.Visible = output.Visible;
                        prior.English = output.English;
                        if prior != *output {
                            label.clear();
                        }
                    }
                    let pix = if (output.Visible && !waiting) || moving {
                        Some({
                            if ticking
                                || (output.Mode == 4
                                    && output.Layers.iter().any(|l| l.gif.is_some()))
                            {
                                frames.draw_live(output, 1., &app.phase, &app.gifs)
                            } else {
                                if app.held.is_some() {
                                    let art = match output.Mode {
                                        2 => crate::model::decode(&output.Drawing),
                                        3 => crate::model::decode(&output.Picture),
                                        _ => None,
                                    };
                                    crate::render::render(output, art.as_ref(), 1.)
                                } else {
                                    app.raster()
                                }
                            }
                        })
                    } else {
                        None
                    };
                    let output = app.overlay_config();
                    let available = !moving
                        && m.primary
                        && output.X == 0
                        && output.Y == 0
                        && pix.as_ref().is_some_and(|p| p.width() <= 1024);
                    if let Some(bar) = &bridge {
                        crate::gamebar::Bridge::publish(
                            bar,
                            output,
                            &label,
                            if available { pix.as_ref() } else { None },
                        );
                        pinned = bar.presenting();
                        if available && !pinned && changed {
                            SetTimer(h, 3, 32, None);
                        }
                    }
                    if let Some(pix) = pix.filter(|_| !available || !pinned) {
                        overlay(ov, output, m, &pix, moving);
                        if moving && IsWindowVisible(h) != 0 {
                            // Keep Escape and mouse capture on the independent drag handle.
                            SetActiveWindow(ov);
                            if GetActiveWindow() == ov {
                                ShowWindow(h, SW_HIDE);
                            } else {
                                app.finish_move(false);
                                redraw = true;
                                continue;
                            }
                        }
                    } else {
                        ShowWindow(ov, SW_HIDE);
                    }
                    if changed {
                        last = Some(output.clone());
                        SetTimer(h, 2, 350, None);
                    }
                }
            }
            let mut msg: MSG = zeroed();
            // Drain motion without repainting or cloning the preset for each mouse report.
            let mut mouse_change = false;
            loop {
                if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                    app.quit = true;
                    break;
                }
                if msg.hwnd != h || !matches!(msg.message, WM_INPUT | WM_INPUT_DEVICE_CHANGE) {
                    break;
                }
                let next = if msg.message == WM_INPUT {
                    raw_mouse(msg.lParam, buttons)
                } else {
                    0
                };
                DefWindowProcW(h, msg.message, msg.wParam, msg.lParam);
                if next != buttons {
                    let foreground = GetForegroundWindow() as usize;
                    if mouse_hold.owner != foreground {
                        mouse_hold.owner = foreground;
                        mouse_hold.confirmed = 0;
                        buttons = next & !buttons;
                    } else {
                        buttons = next;
                        mouse_hold.confirmed &= buttons;
                    }
                    mouse_change = true;
                    break;
                }
            }
            if app.quit {
                break;
            }
            if mouse_change {
                if polling && GetForegroundWindow() != h {
                    let before = (app.pressed_bindings(), app.c.Visible);
                    if let Some(name) = app.poll_bindings(true, None, buttons) {
                        selected = Some(name);
                        redraw = true;
                    }
                    redraw |= before != (app.pressed_bindings(), app.c.Visible);
                }
                continue;
            }
            let (id, v, l) = (msg.message, msg.wParam, msg.lParam);
            if msg.hwnd == h {
                match id {
                    CLOSE_REQUEST => {
                        if in_tray {
                            break;
                        }
                        if IsIconic(h) != 0 {
                            ShowWindow(h, SW_RESTORE);
                        }
                        app.request_close();
                        redraw = true;
                        continue;
                    }
                    TRAY_EVENT if in_tray => {
                        let cmd = match l as u32 {
                            WM_LBUTTONUP => 1,
                            WM_RBUTTONUP => tray_menu(h, app.c.English),
                            _ => 0,
                        };
                        if cmd == 2 {
                            break;
                        }
                        if cmd == 1 {
                            ShowWindow(h, SW_SHOW);
                            SetForegroundWindow(h);
                        }
                        continue;
                    }
                    SHELL_RESET if in_tray => {
                        if !tray_icon(h, true) {
                            ShowWindow(h, SW_SHOW);
                        }
                        continue;
                    }
                    _ => {}
                }
            }
            if id == WM_TIMER && msg.hwnd == h {
                if v == 5 {
                    let fg = GetForegroundWindow();
                    buttons =
                        mouse_hold.reconcile(fg as usize, buttons, |key| GetAsyncKeyState(key) < 0);
                    let external = fg != h || in_tray || IsIconic(h) != 0;
                    let before = (app.pressed_bindings(), app.c.Visible);
                    if let Some(name) =
                        app.poll_bindings(external, None, if external { buttons } else { 0 })
                    {
                        selected = Some(name);
                        redraw = true;
                    }
                    redraw |= before != (app.pressed_bindings(), app.c.Visible);
                    continue;
                }
                if v == 4 {
                    if ticking {
                        let external = GetForegroundWindow() != h;
                        let trigger = if !external && !in_tray && app.show_motion() {
                            app.simulate
                        } else {
                            0
                        };
                        let left =
                            trigger == 2 || (external && GetAsyncKeyState(VK_LBUTTON as i32) < 0);
                        let right =
                            trigger == 3 || (external && GetAsyncKeyState(VK_RBUTTON as i32) < 0);
                        let output = app.held.as_ref().unwrap_or(&app.c);
                        let phase = player.tick(
                            output,
                            animation_clock.elapsed().as_secs_f64() * 1000.,
                            left,
                            right,
                        );
                        let gif_changed = app
                            .gifs
                            .tick(output, animation_clock.elapsed().as_secs_f64() * 1000.);
                        if app.phase != phase || gif_changed {
                            app.phase = phase;
                            frame_changed = output.Visible;
                            redraw = app.show_motion();
                        }
                    }
                    continue;
                }
                KillTimer(h, v);
                if v == 3 {
                    if !app.choice && bridge.is_none() {
                        bridge = crate::gamebar::Bridge::open(&bar_path);
                        if bridge.is_some() {
                            last = None;
                        }
                    }
                    SetTimer(h, 3, if bridge.is_some() { 150 } else { 1500 }, None);
                    if let Some(bar) = &bridge {
                        let (active, cmd) = bar.tick();
                        let through = bar.pinned_click_through();
                        if app.pinned_click_through != through {
                            app.pinned_click_through = through;
                            redraw = true;
                        }
                        if pinned != active {
                            pinned = active;
                            if active {
                                ShowWindow(ov, SW_HIDE);
                            } else {
                                last = None;
                            }
                        }
                        if matches!(cmd, 1..=3) {
                            selected = app.widget_command(cmd);
                            redraw = true;
                        }
                    }
                    continue;
                }
                if v == 2 {
                    app.save();
                    continue;
                }
            }
            if id == WM_APP {
                app.screens = screens();
                last = None;
            }
            if id == WM_HOTKEY && app.hot != 0 && v == app.hot as usize {
                if !app.capture && !moving {
                    app.c.Visible = !app.c.Visible;
                    redraw = true;
                }
                continue;
            }
            if moving {
                if id == WM_APP + 1 && msg.hwnd == ov
                    || id == WM_RBUTTONDOWN
                    || id == WM_KEYDOWN && v == 27
                    || id == WM_LBUTTONDOWN && msg.hwnd != ov
                {
                    app.finish_move(false);
                    ReleaseCapture();
                    redraw = true;
                    continue;
                }
                if msg.hwnd == ov {
                    if id == WM_LBUTTONDOWN {
                        SetCapture(ov);
                        origin = Some((msg.pt.x - app.c.X, msg.pt.y - app.c.Y));
                        continue;
                    }
                    if let Some((x, y)) = origin {
                        if id == WM_MOUSEMOVE || id == WM_LBUTTONUP {
                            app.c.X = msg.pt.x - x;
                            app.c.Y = msg.pt.y - y;
                            app.clamp_position();
                            if id == WM_LBUTTONUP {
                                ReleaseCapture();
                                app.finish_move(true);
                                redraw = true;
                            }
                            continue;
                        }
                    }
                }
            }
            if msg.hwnd == h {
                let mods = modifiers();
                redraw = true;
                if app.recording_input() {
                    let button = match id {
                        WM_LBUTTONDOWN => 1,
                        WM_RBUTTONDOWN => 2,
                        WM_MBUTTONDOWN => 4,
                        WM_XBUTTONDOWN => {
                            if v >> 16 == 1 {
                                5
                            } else {
                                6
                            }
                        }
                        _ => 0,
                    };
                    if button != 0 {
                        app.shortcut(button, mods);
                        continue;
                    }
                }
                // Process clicks in Mira immediately, even when both edges fall between timer ticks.
                if polling && matches!(id, WM_RBUTTONDOWN | WM_RBUTTONUP) {
                    if let Some(name) = app.poll_bindings(false, Some(id == WM_RBUTTONDOWN), 0) {
                        selected = Some(name);
                    }
                }
                match id {
                    windows_sys::Win32::UI::Controls::WM_MOUSELEAVE => {
                        tracking = false;
                        events.push(Event::PointerGone);
                        continue;
                    }
                    WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN
                    | WM_RBUTTONUP => {
                        let pos =
                            pos2((l as i16) as f32 / scale, ((l >> 16) as i16) as f32 / scale);
                        if id == WM_MOUSEMOVE && !tracking {
                            let mut track = TRACKMOUSEEVENT {
                                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                                dwFlags: TME_LEAVE,
                                hwndTrack: h,
                                dwHoverTime: 0,
                            };
                            tracking = TrackMouseEvent(&mut track) != 0;
                        } else if id == WM_MOUSEMOVE && mouse == pos {
                            redraw = false;
                            continue;
                        }
                        mouse = pos;
                        events.push(Event::PointerMoved(pos));
                        if id != WM_MOUSEMOVE {
                            let pressed = id == WM_LBUTTONDOWN || id == WM_RBUTTONDOWN;
                            if pressed {
                                // We consume mouse presses before DefWindowProc can focus the window.
                                if GetForegroundWindow() == h && GetFocus() != h {
                                    SetFocus(h);
                                }
                                SetCapture(h);
                            } else {
                                ReleaseCapture();
                            }
                            events.push(Event::PointerButton {
                                pos,
                                pressed,
                                button: if id == WM_LBUTTONDOWN || id == WM_LBUTTONUP {
                                    egui::PointerButton::Primary
                                } else {
                                    egui::PointerButton::Secondary
                                },
                                modifiers: mods,
                            });
                        }
                        continue;
                    }
                    WM_MOUSEWHEEL if !app.choice && !app.capture && (mods.ctrl || v & 8 != 0) => {
                        let delta = (v >> 16) as i16;
                        if delta != 0 {
                            app.zoom_by(5 * delta.signum() as i32);
                        }
                        continue;
                    }
                    WM_KEYDOWN
                        if !app.choice
                            && !app.capture
                            && mods.ctrl
                            && !mods.alt
                            && matches!(v, 0xBB | 0xBD | 0x6B | 0x6D | 0x30 | 0x60) =>
                    {
                        app.zoom_by(match v {
                            0xBB | 0x6B => 5,
                            0xBD | 0x6D => -5,
                            _ => 0,
                        });
                        continue;
                    }
                    WM_MOUSEWHEEL => {
                        events.push(Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: vec2(0., ((v >> 16) as i16) as f32 / 3.),
                            modifiers: mods,
                            phase: egui::TouchPhase::Move,
                        });
                        continue;
                    }
                    WM_KEYDOWN | WM_SYSKEYDOWN if app.capture => {
                        app.shortcut(v as i32, mods);
                        continue;
                    }
                    WM_KEYDOWN | WM_KEYUP => {
                        if let Some(key) = key(v) {
                            events.push(Event::Key {
                                key,
                                physical_key: None,
                                pressed: id == WM_KEYDOWN,
                                repeat: (l & (1 << 30)) != 0,
                                modifiers: mods,
                            });
                        }
                    }
                    WM_CHAR => {
                        if let Some(ch) = char::from_u32(v as u32).filter(|ch| !ch.is_control()) {
                            events.push(Event::Text(ch.to_string()));
                        }
                        continue;
                    }
                    _ => {}
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if !app.choice {
            app.save();
        }
        if app.hot != 0 {
            UnregisterHotKey(h, app.hot);
        }
        if in_tray {
            tray_icon(h, false);
        }
        drop(app);
        DestroyWindow(ov);
        DestroyWindow(h);
        CloseHandle(mutex);
    }
}

#[cfg(test)]
#[test]
#[ignore = "Interactive desktop test; requires an isolated LOCALAPPDATA"]
fn desktop_window() {
    assert!(
        std::env::var("LOCALAPPDATA")
            .unwrap()
            .ends_with("mira-window-test")
    );
    start(true, true);
}
