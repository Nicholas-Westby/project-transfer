//! A file that a test keeps in the way of a transfer.

use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;

/// A file that nothing can replace or remove, until this is dropped.
#[cfg(windows)]
pub struct Kept(#[allow(dead_code)] std::fs::File);

#[cfg(windows)]
pub fn keep(file: &Path) -> Kept {
    use std::os::windows::fs::OpenOptionsExt;
    let open = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(file);
    Kept(open.unwrap())
}

#[cfg(unix)]
pub struct Kept(PathBuf);

#[cfg(unix)]
pub fn keep(file: &Path) -> Kept {
    use std::os::unix::fs::PermissionsExt;
    let dir = file.parent().unwrap();
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    Kept(dir.to_path_buf())
}

#[cfg(unix)]
impl Drop for Kept {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}
