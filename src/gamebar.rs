//! Local UWP bridge. The widget creates the fixed-size file in its own LocalState.
//! The editor writes frames. Only visibility and previous/next commands go back.
use crate::model::Config;
use std::{
    fs::OpenOptions,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    ptr::null,
    sync::atomic::{AtomicU32, Ordering::SeqCst},
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    Storage::FileSystem::*,
    System::{Memory::*, SystemInformation::GetTickCount64},
};
const CAPACITY: usize = 256 + 1024 * 1024 * 4;
pub fn path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join(r"Packages\CrosshairMira.GameBar_e3yegcv8qzzhg\LocalState\Mira-v1.bin")
}
pub struct Bridge {
    view: MEMORY_MAPPED_VIEW_ADDRESS,
}
impl Bridge {
    pub fn open(path: &Path) -> Option<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
            .ok()?;
        let meta = file.metadata().ok()?;
        if !meta.is_file()
            || meta.len() != CAPACITY as u64
            || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        {
            return None;
        }
        unsafe {
            let mut info = std::mem::zeroed::<BY_HANDLE_FILE_INFORMATION>();
            if GetFileInformationByHandle(file.as_raw_handle(), &mut info) == 0
                || info.nNumberOfLinks != 1
            {
                return None;
            }
            let handle = CreateFileMappingW(
                file.as_raw_handle(),
                null(),
                PAGE_READWRITE,
                0,
                CAPACITY as u32,
                null(),
            );
            if handle.is_null() {
                return None;
            }
            let view = MapViewOfFile(handle, FILE_MAP_WRITE, 0, 0, CAPACITY);
            CloseHandle(handle);
            if view.Value.is_null() {
                return None;
            }
            let channel = Self { view };
            for n in [0, 1, 2, 6, 7, 48] {
                channel.word(n).store(0, SeqCst);
            }
            Some(channel)
        }
    }
    fn word(&self, n: usize) -> &AtomicU32 {
        assert!(n < 64);
        // MapViewOfFile returns a page-aligned view retained until Drop.
        unsafe { &*self.view.Value.cast::<AtomicU32>().add(n) }
    }
    #[cfg(test)]
    pub(crate) fn frame_state(&self) -> (u32, u32, bool) {
        (
            self.word(3).load(SeqCst),
            self.word(4).load(SeqCst),
            self.word(5).load(SeqCst) & 1 != 0,
        )
    }
    // A heartbeat alone can describe a pinned but empty widget. Require the
    // widget to acknowledge a non-empty image from this continuous visible run.
    pub fn presenting(&self) -> bool {
        let beat = self.word(1).load(SeqCst);
        let run = self.word(48).load(SeqCst);
        let ack = self.word(7).load(SeqCst);
        let revision = self.word(3).load(SeqCst);
        let now = unsafe { GetTickCount64() } as u32;
        run != 0
            && self.word(6).load(SeqCst) == run
            && ack != 0
            && ack % 2 == 0
            && ack.wrapping_sub(run) <= revision.wrapping_sub(run)
            && beat != 0
            && now.wrapping_sub(beat) < 300
    }
    pub fn pinned_click_through(&self) -> Option<bool> {
        let now = unsafe { GetTickCount64() } as u32;
        let stamp = self.word(49).load(SeqCst);
        let state = self.word(50).load(SeqCst);
        (stamp != 0 && now.wrapping_sub(stamp) < 1800 && state & 1 != 0).then_some(state & 32 != 0)
    }
    pub fn tick(&self) -> (bool, u32) {
        let now = unsafe { GetTickCount64() } as u32;
        self.word(0).store(now, SeqCst);

        let cmd = self.word(2).swap(0, SeqCst);
        (self.presenting(), cmd)
    }
    pub fn publish(&self, c: &Config, name: &str, image: Option<&tiny_skia::Pixmap>) {
        // A single writer publishes odd/even revisions. The reader retries torn frames.
        let rev = self.word(3).load(SeqCst).wrapping_add(2).max(2) & !1;
        self.word(3).store(rev - 1, SeqCst);
        let frame = image.filter(|p| c.Visible && p.width() == p.height() && p.width() <= 1024);
        if frame.is_none() {
            self.word(48).store(0, SeqCst);
        } else if self.word(48).load(SeqCst) == 0 {
            self.word(48).store(rev, SeqCst);
        }
        self.word(4).store(frame.map_or(0, |p| p.width()), SeqCst);
        self.word(5)
            .store(c.Visible as u32 | ((c.English as u32) << 1), SeqCst);
        let mut label = [0u16; 80];
        for (dst, ch) in label.iter_mut().take(79).zip(name.encode_utf16()) {
            *dst = ch;
        }
        unsafe {
            let base = self.view.Value.cast::<u8>();
            std::ptr::copy_nonoverlapping(label.as_ptr().cast::<u8>(), base.add(32), 160);
            if let Some(img) = frame {
                for (i, p) in img.data().chunks_exact(4).enumerate() {
                    base.add(256 + i * 4)
                        .cast::<u32>()
                        .write_volatile(u32::from_le_bytes([p[2], p[1], p[0], p[3]]));
                }
            }
        }
        self.word(3).store(rev, SeqCst);
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.word(0).store(0, SeqCst);
        unsafe {
            UnmapViewOfFile(self.view);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exchange() {
        let p = PathBuf::from(format!("target/bridge-{}.bin", std::process::id()));
        let f = std::fs::File::create_new(&p).unwrap();
        assert!(Bridge::open(&p).is_none());
        f.set_len(CAPACITY as u64).unwrap();
        drop(f);
        let b = Bridge::open(&p).unwrap();
        let c = Config::default();
        let img = crate::render::render(&c, None, 1.);
        b.publish(&c, "Мята", Some(&img));
        assert_eq!(b.word(4).load(SeqCst), img.width());
        assert_eq!(b.word(3).load(SeqCst) % 2, 0);
        b.word(2).store(3, SeqCst);
        assert_eq!(b.tick(), (false, 3));
        b.word(1).store(unsafe { GetTickCount64() } as u32, SeqCst);
        assert!(!b.presenting());
        let seq = b.frame_state().0;
        b.word(6).store(seq, SeqCst);
        b.word(7).store(seq, SeqCst);
        assert_eq!(b.tick(), (true, 0));
        b.publish(&c, "", Some(&img));
        assert!(b.presenting());
        b.publish(&c, "", None);
        assert!(!b.presenting());
        b.publish(&c, "", Some(&img));
        assert!(!b.presenting());
        let seq = b.frame_state().0;
        b.word(6).store(seq, SeqCst);
        b.word(7).store(seq, SeqCst);
        assert!(b.presenting());
        b.word(1).store(
            (unsafe { GetTickCount64() } as u32).wrapping_sub(2000),
            SeqCst,
        );
        assert!(!b.tick().0);
        assert_eq!(b.pinned_click_through(), None);
        b.word(49).store(unsafe { GetTickCount64() } as u32, SeqCst);
        b.word(50).store(15, SeqCst);
        assert_eq!(b.pinned_click_through(), Some(false));
        b.word(50).store(47, SeqCst);
        assert_eq!(b.pinned_click_through(), Some(true));
        b.word(49).store(
            (unsafe { GetTickCount64() } as u32).wrapping_sub(2500),
            SeqCst,
        );
        assert_eq!(b.pinned_click_through(), None);
        drop(b);
        std::fs::remove_file(p).unwrap();
    }
}

// Only unpack the widget bundled at compile time. No external archives or paths.
pub fn install() -> bool {
    use std::{fs, io::Cursor, os::windows::process::CommandExt, process::Command};
    fn register() -> std::io::Result<bool> {
        let dir = crate::model::data_dir().join("GameBar");
        fs::create_dir_all(&dir)?;
        let dest = dir.join(format!("widget-0.3.0.9-{}", unsafe { GetTickCount64() }));
        {
            fs::create_dir(&dest)?;
            let bytes = include_bytes!("../gamebar/widget.zip");
            let mut archive = zip::ZipArchive::new(Cursor::new(&bytes[..]))?;
            archive.extract(&dest)?;
        }
        let powershell =
            PathBuf::from(std::env::var_os("SystemRoot").ok_or(std::io::ErrorKind::NotFound)?)
                .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let status=Command::new(powershell).creation_flags(0x08000000)
          .env("MIRA_WIDGET_MANIFEST",dest.join("AppxManifest.xml"))
          .args(["-NoProfile","-NonInteractive","-Command",
             "$ErrorActionPreference='Stop'; $p=Get-AppxPackage CrosshairMira.GameBar; if(!$p -or [version]$p.Version -lt [version]'0.3.0.9'){ Add-AppxPackage -Register $env:MIRA_WIDGET_MANIFEST }else{exit 20}"])
          .status()?;
        if status.code() == Some(20) {
            // This staging directory was created above and never registered.
            fs::remove_dir_all(&dest)?;
            return Ok(true);
        }
        Ok(status.success())
    }
    if !register().unwrap_or(false) {
        return false;
    }
    // Registering the package stops the previous instance. Activate the widget
    // through Game Bar instead of launching its standalone application window.
    let url: Vec<u16> =
        "ms-gamebar:activate/CrosshairMira.GameBar_e3yegcv8qzzhg_Mira_MiraCrosshair"
            .encode_utf16()
            .chain([0])
            .collect();
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            null(),
            url.as_ptr(),
            null(),
            null(),
            1,
        );
    }
    true
}
