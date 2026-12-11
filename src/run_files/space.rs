//! How much room a disk has, to say no to a run's files before any of
//! them travel rather than halfway through.

use std::path::Path;

/// The bytes this user may still write on the disk that holds `path`, or
/// None when the system doesn't say.
#[cfg(unix)]
pub fn free(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: a NUL-ended path that outlives the call, and room for the
    // answer, which is read only once the call says it wrote it.
    let stat = unsafe {
        if libc::statvfs(c.as_ptr(), stat.as_mut_ptr()) != 0 {
            return None;
        }
        stat.assume_init()
    };
    // Their widths differ between systems: 32 bits on a Mac.
    #[allow(clippy::useless_conversion)]
    let (blocks, size) = (u64::from(stat.f_bavail), u64::from(stat.f_frsize));
    blocks.checked_mul(size)
}

#[cfg(windows)]
pub fn free(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut available = 0u64;
    // SAFETY: a NUL-ended name that outlives the call, one place for the
    // answer, and null for the two the call may leave out.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &raw mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(available)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disk_says_how_much_room_it_has() {
        let dir = tempfile::tempdir().unwrap();
        let room = free(dir.path()).expect("the disk says");
        assert!(room > 0);
        assert_eq!(free(&dir.path().join("not there")), None);
    }
}
