use std::{
    fs, io,
    path::{Path, PathBuf},
};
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
