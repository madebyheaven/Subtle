use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
const MANIFEST: &str = include_str!(concat!(env!("OUT_DIR"), "/files.txt"));
pub const CACHE: &str = "engine/SubtleTemp";
pub struct Item {
    pub path: PathBuf,
    pub hash: String,
    pub shared: bool,
}
#[derive(Default)]
pub struct Files {
    pub items: Vec<Item>,
    pub keep: Vec<String>,
    pub dirs: Vec<(PathBuf, bool)>,
}
fn plain(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !m.is_symlink()
}
pub fn safe(path: &Path) -> bool {
    path.ancestors()
        .all(|p| fs::symlink_metadata(p).is_ok_and(|m| plain(&m)))
}
pub fn prepare_cache(root: &Path) -> io::Result<PathBuf> {
    let tmp = root.join("engine").join("SubtleTemp");
    for d in [&tmp, &tmp.join("TranslucentTB")] {
        if !safe(d.parent().unwrap()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if !d.try_exists()? {
            fs::create_dir(d)?;
        }
        if !safe(d) || !d.is_dir() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(tmp)
}
impl Files {
    fn add(&mut self, path: PathBuf, expected: Option<&str>, shared: bool) {
        if let Err(e) = fs::symlink_metadata(&path) {
            if e.kind() != io::ErrorKind::NotFound {
                self.keep.push(format!("{} ({e})", path.display()));
            }
            return;
        }
        if !safe(&path) || !path.is_file() {
            self.keep
                .push(format!("{} (link or unusual file)", path.display()));
            return;
        }
        let hash = fs::File::open(&path).and_then(|mut f| {
            let mut h = Sha256::new();
            io::copy(&mut f, &mut h)?;
            Ok(format!("{:x}", h.finalize()))
        });
        match hash {
            Ok(hash) if expected.is_none_or(|v| v == hash) => {
                self.items.push(Item { path, hash, shared })
            }
            Ok(_) => self.keep.push(format!("{} (modified)", path.display())),
            Err(e) => self.keep.push(format!("{} ({e})", path.display())),
        }
    }
    fn directory(&mut self, path: PathBuf, shared: bool) {
        if path.is_dir() && safe(&path) {
            self.dirs.push((path, shared));
        }
    }
    fn cache(&mut self, path: PathBuf, shared: bool) {
        if !path.exists() {
            return;
        }
        if !safe(&path) {
            self.keep
                .push(format!("{} (linked location)", path.display()));
            return;
        }
        for row in MANIFEST.lines() {
            let (hash, name) = row.split_once(' ').unwrap();
            if matches!(name, "engine/ExplorerTAP.dll" | "engine/ExplorerHooks.dll") {
                self.add(path.join(&name[7..]), Some(hash), shared);
            }
        }
        match fs::read_dir(&path) {
            Ok(entries) => {
                for e in entries.flatten() {
                    let name = e.file_name();
                    if name
                        .to_str()
                        .and_then(|n| n.strip_suffix(".log"))
                        .is_some_and(|n| n.len() == 10 && n.bytes().all(|c| c.is_ascii_digit()))
                    {
                        self.add(e.path(), None, shared);
                    }
                }
            }
            Err(e) => self.keep.push(format!("{} ({e})", path.display())),
        }
        self.directory(path, shared);
    }
    pub fn scan(exe: &Path, legacy: &Path) -> Self {
        let root = exe.parent().unwrap();
        let mut f = Self::default();
        for row in MANIFEST.lines() {
            let (hash, name) = row.split_once(' ').unwrap();
            f.add(
                root.join(name.replace('/', std::path::MAIN_SEPARATOR_STR)),
                Some(hash),
                false,
            );
        }
        for path in [
            root.join("Subtle.ini"),
            root.join("engine").join("settings.json"),
        ] {
            f.add(path, None, false);
        }
        let tmp = root.join(CACHE.replace('/', std::path::MAIN_SEPARATOR_STR));
        let cache = tmp.join("TranslucentTB");
        f.cache(cache.clone(), false);
        if legacy != cache {
            f.cache(legacy.to_owned(), true);
        }
        f.add(exe.to_owned(), None, false);
        for dir in [
            tmp,
            root.join("engine").join("Assets"),
            root.join("engine"),
            root.join("licenses"),
        ] {
            f.directory(dir, false);
        }
        if root
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("Subtle"))
        {
            f.directory(root.to_owned(), false);
        }
        f
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_manifest_matches_bundle() {
        let mut count = 0;
        for row in MANIFEST.lines() {
            let (hash, name) = row.split_once(' ').unwrap();
            assert!(!name.contains("..") && !Path::new(name).is_absolute());
            let mut files = Files::default();
            files.add(
                Path::new(env!("CARGO_MANIFEST_DIR")).join(name),
                Some(hash),
                false,
            );
            assert_eq!(files.items.len(), 1, "{name}");
            count += 1;
        }
        assert_eq!(count, 14);
    }
    #[test]
    fn scope() {
        let dir = std::env::temp_dir().join(format!("subtle-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let root = dir.join("Subtle");
        fs::create_dir_all(root.join("engine")).unwrap();
        let exe = root.join("Subtle.exe");
        let legacy = dir.join("TranslucentTB");
        fs::create_dir(&legacy).unwrap();
        let private = prepare_cache(&root).unwrap().join("TranslucentTB");
        for p in [
            exe.clone(),
            root.join("README.md"),
            root.join("personal.txt"),
            legacy.join("1700000000.log"),
            legacy.join("notes.log"),
            private.join("1700000001.log"),
        ] {
            fs::write(p, "test").unwrap();
        }
        let f = Files::scan(&exe, &legacy);
        assert_eq!(f.items.len(), 3);
        assert_eq!(f.items.iter().filter(|i| i.shared).count(), 1);
        assert_eq!(f.keep.len(), 1);
        assert!(f.items.iter().any(|i| i.path == exe && i.hash.len() == 64));
        assert!(f.dirs.contains(&(root.clone(), false)));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("personal.txt"), root.join("Subtle.ini")).unwrap();
            assert_eq!(Files::scan(&exe, &legacy).items.len(), 3);
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
