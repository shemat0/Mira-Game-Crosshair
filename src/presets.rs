use crate::model::{Config, Entry, Library, decode};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::*;

pub const DIRS: [&str; 2] = ["Presets", "Drawings"];
const MAX: u64 = 8 * 1024 * 1024;
const BUDGET: u64 = 256 * 1024 * 1024;

fn invalid() -> io::Error {
    ErrorKind::InvalidData.into()
}
pub fn valid(name: &str) -> bool {
    if name.is_empty()
        || name.trim() != name
        || name.chars().count() > 36
        || !name.chars().all(
            |c| matches!(c,'a'..='z'|'A'..='Z'|'а'..='я'|'А'..='Я'|'ё'|'Ё'|'0'..='9'|' '|'-'|'_'),
        )
    {
        return false;
    }
    let n = name.to_ascii_uppercase();
    !matches!(n.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !matches!(
            n.as_bytes(),
            [b'C', b'O', b'M', b'0'..=b'9'] | [b'L', b'P', b'T', b'0'..=b'9']
        )
}

// Hold the directories without FILE_SHARE_DELETE for the duration of each operation.
// Never follow a junction, symlink or other reparse point at the folder or file.
pub(crate) fn lock_dir(path: &Path) -> io::Result<File> {
    let f = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let meta = f.metadata()?;
    if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(invalid());
    }
    Ok(f)
}
fn read(path: &Path, limit: u64) -> io::Result<String> {
    let f = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let m = f.metadata()?;
    if !m.is_file() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 || m.len() > limit {
        return Err(invalid());
    }
    let mut s = String::new();
    f.take(limit + 1).read_to_string(&mut s)?;
    if s.len() as u64 > limit || s.contains("<!") {
        return Err(invalid());
    }
    Ok(s)
}
fn exists(p: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(p) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}
// Serialize data only. The filename is the sole source of the display name.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MiraPreset {
    version: u8,
    style: Config,
}
fn check(c: &mut Config) -> io::Result<()> {
    if !(0..=4).contains(&c.Mode)
        || c.Layers.len() > crate::model::MAX_LAYERS
        || [&c.Color, &c.EdgeColor, &c.OuterColor]
            .iter()
            .any(|s| s.len() > 16)
    {
        return Err(invalid());
    }
    c.normalize();
    if c.Mode == 4 {
        if c.Layers.iter().all(|l| l.png.is_empty()) {
            return Err(invalid());
        }
        let mut budget = crate::playback::BUDGET;
        for layer in &c.Layers {
            crate::playback::validate(layer, &mut budget).ok_or_else(invalid)?;
            if !layer.png.is_empty()
                && decode(&layer.png).ok_or_else(invalid)?.dimensions()
                    != (layer.canvas.Width as u32, layer.canvas.Height as u32)
            {
                return Err(invalid());
            }
        }
    } else {
        c.Layers.clear();
        c.Active = 0;
    }
    if c.Mode == 2 {
        let img = decode(&c.Drawing).ok_or_else(invalid)?;
        if img.dimensions() != (c.Canvas.Width as u32, c.Canvas.Height as u32) {
            return Err(invalid());
        }
    } else {
        c.Drawing.clear();
    }
    if c.Mode == 3 {
        decode(&c.Picture).ok_or_else(invalid)?;
    } else {
        c.Picture.clear();
    }
    Ok(())
}
fn parse(s: &str) -> io::Result<Config> {
    let xml = s.trim_start_matches('\u{feff}').trim();
    if !xml.starts_with("<MiraPreset>") || !xml.ends_with("</MiraPreset>") {
        return Err(invalid());
    }
    let mut preset: MiraPreset = quick_xml::de::from_str(xml).map_err(|_| invalid())?;
    if preset.version != 1 {
        return Err(invalid());
    }
    check(&mut preset.style)?;
    Ok(preset.style)
}
fn category(c: &Config) -> usize {
    usize::from(matches!(c.Mode, 2 | 4))
}
fn serialized(style: &Config) -> io::Result<String> {
    let mut style = style.clone();
    check(&mut style)?;
    let xml = quick_xml::se::to_string(&MiraPreset { version: 1, style }).map_err(|_| invalid())?;
    if xml.len() as u64 > MAX {
        return Err(invalid());
    }

    Ok(xml)
}
pub fn import(path: &Path) -> Option<crate::import::Batch> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mira"))
    {
        return crate::import::load(path);
    }
    let style = parse(&read(path, MAX).ok()?).ok()?;
    let name = path
        .file_stem()?
        .to_str()
        .filter(|n| valid(n))
        .unwrap_or("Mira");
    Some(vec![Some((name.into(), style))])
}
pub fn export(path: &Path, style: &Config) -> io::Result<()> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mira"))
    {
        return Err(invalid());
    }
    let mut portable = Config::default();
    portable.apply(style.clone());
    let xml = serialized(&portable)?;
    let mut out = File::create_new(path)?;
    out.write_all(xml.as_bytes())?;
    out.sync_all()
}
pub struct Store {
    root: PathBuf,
    _locks: [File; 3],
}
impl Store {
    pub fn open(root: &Path) -> io::Result<Self> {
        let root_lock = lock_dir(root)?;
        let sub = |name: &str| {
            let p = root.join(name);
            if !exists(&p)? {
                fs::create_dir(&p)?;
            }
            lock_dir(&p)
        };
        Ok(Self {
            root: root.to_owned(),
            _locks: [root_lock, sub(DIRS[0])?, sub(DIRS[1])?],
        })
    }
    fn path(&self, name: &str, cat: usize) -> io::Result<PathBuf> {
        if !valid(name) {
            return Err(invalid());
        }
        Ok(self.root.join(DIRS[cat]).join(format!("{name}.mira")))
    }
    pub fn named(&self, name: &str) -> io::Result<Entry> {
        for cat in 0..DIRS.len() {
            let p = self.path(name, cat)?;
            if exists(&p)? {
                let style = parse(&read(&p, MAX)?)?;
                if category(&style) != cat {
                    return Err(invalid());
                }
                return Ok(Entry {
                    Name: name.into(),
                    Style: style,
                });
            }
        }
        Err(invalid())
    }
    fn verify(&self, e: &Entry) -> io::Result<PathBuf> {
        let p = self.path(&e.Name, category(&e.Style))?;
        if parse(&read(&p, MAX)?)? != e.Style {
            return Err(invalid());
        }
        Ok(p)
    }
    pub fn delete(&self, e: &Entry) -> io::Result<()> {
        fs::remove_file(self.verify(e)?)
    }
    pub fn put(&self, name: &str, style: &Config, old: Option<&Entry>) -> io::Result<()> {
        let path = self.path(name, category(style))?;
        let other = self.path(name, 1 - category(style))?;
        let src = if let Some(e) = old {
            if name != e.Name {
                return Err(invalid());
            }
            Some(self.verify(e)?)
        } else {
            None
        };
        let replace = src.as_ref() == Some(&path);
        if (!replace && exists(&path)?) || (src.as_ref() != Some(&other) && exists(&other)?) {
            return Err(ErrorKind::AlreadyExists.into());
        }
        let xml = serialized(style)?;
        // Write a fresh file first. A hard-linked target is replaced, never truncated.
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut f = File::create_new(&temp)?;
        let result = (|| {
            f.write_all(xml.as_bytes())?;
            f.sync_all()?;
            drop(f);
            if replace {
                fs::rename(&temp, &path)?;
            } else {
                use std::os::windows::ffi::OsStrExt;
                let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
                if unsafe {
                    MoveFileExW(
                        wide(&temp).as_ptr(),
                        wide(&path).as_ptr(),
                        MOVEFILE_WRITE_THROUGH,
                    )
                } == 0
                {
                    return Err(io::Error::last_os_error());
                }
            }
            Ok::<_, io::Error>(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result?;
        if let Some(e) = old.filter(|_| !replace) {
            self.delete(e)?;
        }
        Ok(())
    }
    pub fn migrate(&self) -> io::Result<()> {
        let marker = self.root.join("presets-v1.migrated");
        let old = self.root.join("presets.xml");
        if exists(&marker)? {
            return if read(&marker, 16)? == "partial" {
                Err(invalid())
            } else {
                Ok(())
            };
        }
        if !exists(&old)? {
            return Ok(());
        }
        let xml = read(&old, BUDGET)?;
        let lib: Library =
            quick_xml::de::from_str(xml.trim_start_matches('\u{feff}')).map_err(|_| invalid())?;
        let mut used = std::collections::HashSet::new();
        let mut failed = false;
        for (i, mut e) in lib.Items.Entry.into_iter().enumerate() {
            if check(&mut e.Style).is_err() {
                failed = true;
                continue;
            }
            for attempt in 0..=1000 {
                if attempt == 1000 {
                    return Err(invalid());
                }
                let name = if attempt == 0 && valid(&e.Name) {
                    e.Name.clone()
                } else {
                    format!("Preset {}-{}", i + 1, attempt + 1)
                };
                if !used.insert(name.to_lowercase()) {
                    continue;
                }
                let path = self.path(&name, category(&e.Style))?;
                if exists(&path)? {
                    if self
                        .verify(&Entry {
                            Name: name,
                            Style: e.Style.clone(),
                        })
                        .is_ok()
                    {
                        break;
                    }
                    continue;
                }
                match self.put(&name, &e.Style, None) {
                    Ok(()) => break,
                    Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
                    Err(err) => return Err(err),
                }
            }
        }
        let mut done = File::create_new(marker)?;
        if failed {
            done.write_all(b"partial")?;
            return Err(invalid());
        }
        Ok(())
    }
    pub fn list(&self) -> io::Result<(Library, bool)> {
        let mut skipped = false;
        let mut rows = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut budget = BUDGET;
        for (cat, folder) in DIRS.iter().enumerate() {
            for item in fs::read_dir(self.root.join(folder))? {
                let item = item?;
                let Some(raw) = item.file_name().to_str().map(str::to_owned) else {
                    continue;
                };
                let Some(name) = raw.strip_suffix(".mira") else {
                    continue;
                };
                let result = (|| {
                    let path = self.path(name, cat)?;
                    let xml = read(&path, MAX.min(budget))?;
                    let style = parse(&xml)?;
                    if category(&style) != cat || !seen.insert(name.to_lowercase()) {
                        return Err(invalid());
                    }
                    budget -= xml.len() as u64;
                    let stamp = item.metadata()?.modified()?;
                    Ok::<_, io::Error>((
                        stamp,
                        Entry {
                            Name: name.into(),
                            Style: style,
                        },
                    ))
                })();
                match result {
                    Ok(row) => rows.push(row),
                    Err(_) => skipped = true,
                }
            }
        }
        rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.Name.cmp(&b.1.Name)));
        let mut lib = Library::default();
        lib.Items.Entry = rows.into_iter().map(|(_, e)| e).collect();
        Ok((lib, skipped))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::encode;
    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            let path = Path::new("target").join(format!(
                "storage-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn drawing() -> Config {
        let mut c = Config::default();
        c.Mode = 2;
        c.Drawing = encode(&image::RgbaImage::new(65, 65));
        c
    }
    #[test]
    fn rejects_unsafe_names_at_the_file_boundary() {
        let d = TestDir::new();
        let store = Store::open(&d.0).unwrap();
        for name in [
            "",
            " ",
            " A",
            "A ",
            "..",
            "../x",
            r"..\x",
            r"C:\x",
            r"\\server\file",
            "x:stream",
            "CON",
            "cOn",
            "NUL",
            "NuL.txt",
            "aux",
            "PRN",
            "COM0",
            "com9",
            "lpt1",
            "LPT²",
            "CONIN$",
            "x.exe",
            "a|b",
            "a&b",
            "x;",
            "a\"b",
            "%TEMP%",
            "$(x)",
            "<tag>",
            "'",
            "*\n",
            "a\0b",
            "a\u{202e}b",
            &"x".repeat(37),
        ] {
            assert!(!valid(name), "{name:?}");
            assert!(store.put(name, &Config::default(), None).is_err());
        }
        assert!(valid("Ёж_2 - Crosshair"));
        assert!(valid(&"я".repeat(36)));
        for sub in DIRS {
            assert_eq!(fs::read_dir(d.0.join(sub)).unwrap().count(), 0)
        }
    }
    #[test]
    fn migrate_once_preserve_legacy_and_merge_folders() {
        let d = TestDir::new();
        let store = Store::open(&d.0).unwrap();
        let mut lib = Library::default();
        for (name, c) in [
            ("Red", Config::default()),
            ("Ёж", drawing()),
            ("../bad", Config::default()),
            ("red", drawing()),
        ] {
            lib.Items.Entry.push(Entry {
                Name: name.into(),
                Style: c,
            });
        }
        let xml = quick_xml::se::to_string(&lib).unwrap();
        let old = d.0.join("presets.xml");
        fs::write(&old, &xml).unwrap();
        store.migrate().unwrap();
        store.migrate().unwrap();
        let (merged, skipped) = store.list().unwrap();
        assert!(!skipped);
        assert_eq!(merged.Items.Entry.len(), 4);
        assert!(d.0.join("Presets/Red.mira").is_file());
        assert!(d.0.join("Drawings/Ёж.mira").is_file());
        assert_eq!(fs::read_to_string(old).unwrap(), xml);
        let e = merged.Items.Entry.iter().find(|e| e.Name == "Red").unwrap();
        store.delete(e).unwrap();
        store.migrate().unwrap();
        assert_eq!(store.list().unwrap().0.Items.Entry.len(), 3);
    }
    #[test]
    fn update_move_and_delete_with_stale_file_protection() {
        let d = TestDir::new();
        let store = Store::open(&d.0).unwrap();
        let mut c = Config::default();
        store.put("Test", &c, None).unwrap();
        assert!(store.put("test", &drawing(), None).is_err());
        let get = || store.list().unwrap().0.Items.Entry.pop().unwrap();
        let e = get();
        c.Gap = 17;
        store.put("Test", &c, Some(&e)).unwrap();
        assert!(store.delete(&e).is_err());
        assert_eq!(get().Style.Gap, 17);
        store.put("Test", &drawing(), Some(&get())).unwrap();
        assert!(!d.0.join("Presets/Test.mira").exists());
        assert!(d.0.join("Drawings/Test.mira").exists());
        c.Mode = 3;
        c.Picture = drawing().Drawing;
        store.put("Test", &c, Some(&get())).unwrap();
        assert_eq!(get().Style, c);
        store.delete(&get()).unwrap();
        assert!(store.list().unwrap().0.Items.Entry.is_empty());
    }
    #[test]
    fn skip_bad_files_without_overwriting_them_or_following_links() {
        let d = TestDir::new();
        let store = Store::open(&d.0).unwrap();
        let p = d.0.join("Presets");
        fs::write(p.join("bad.mira"), "<!DOCTYPE x>").unwrap();
        fs::write(p.join("broken.mira"), "<MiraPreset>").unwrap();
        File::create_new(p.join("big.mira"))
            .unwrap()
            .set_len(MAX + 1)
            .unwrap();
        store.put("Good", &Config::default(), None).unwrap();
        let outside = d.0.join("outside");
        fs::hard_link(p.join("Good.mira"), &outside).unwrap();
        let before = fs::read(&outside).unwrap();
        let (mut lib, skipped) = store.list().unwrap();
        assert!(skipped);
        assert_eq!(lib.Items.Entry.len(), 1);
        assert!(store.put("bad", &Config::default(), None).is_err());
        let e = lib.Items.Entry.pop().unwrap();
        store.put("Good", &drawing(), Some(&e)).unwrap();
        assert_eq!(before, fs::read(outside).unwrap());
        assert_eq!(
            fs::read_to_string(p.join("bad.mira")).unwrap(),
            "<!DOCTYPE x>"
        );
    }
}
