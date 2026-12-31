//! What Linux says of the disk that a folder is on.

/// How a disk is there: the kind of its file system, such as `ext4`, and the
/// options that go with it.
pub struct Mount {
    pub kind: String,
    pub options: String,
}

/// The one that `folder` is on. None where nothing says so.
#[cfg(target_os = "linux")]
pub fn of(folder: &std::path::Path) -> Option<Mount> {
    use std::os::unix::fs::MetadataExt;
    let at = std::fs::metadata(folder).ok()?;
    let device = format!("{}:{}", libc::major(at.dev()), libc::minor(at.dev()));
    find(
        &std::fs::read_to_string("/proc/self/mountinfo").ok()?,
        &device,
    )
}

/// The one with this number, by what `mountinfo` says.
#[cfg(any(target_os = "linux", test))]
pub fn find(mountinfo: &str, device: &str) -> Option<Mount> {
    let its = |l: &&str| l.split(' ').nth(2) == Some(device);
    let (_, how) = mountinfo.lines().find(its)?.split_once(" - ")?;
    // The kind, the source and the options.
    let mut how = how.split(' ');
    Some(Mount {
        kind: how.next()?.into(),
        options: how.nth(1).unwrap_or("").into(),
    })
}
