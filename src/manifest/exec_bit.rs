//! Whether a disk keeps the executable bit of its files. One with FAT or
//! exFAT doesn't, nor does one of Windows that another system shows: every
//! file on it has the same bit, whatever it was given.

use std::path::Path;

/// Asks for the disk that the folder `root` is on. It counts as one that
/// keeps the bit where nothing says otherwise.
#[cfg(target_os = "linux")]
pub(super) fn kept_at(root: &Path) -> bool {
    crate::mounts::of(root).is_none_or(|m| kept_by(&m))
}

/// What macOS says of the disk itself, whatever its kind. A share on another
/// computer says nothing of it.
#[cfg(target_os = "macos")]
pub(super) fn kept_at(root: &Path) -> bool {
    use std::ffi::CString;
    use std::mem::{MaybeUninit, size_of};
    use std::os::unix::ffi::OsStrExt;
    #[repr(C)]
    struct Said {
        length: u32,
        all: libc::vol_capabilities_attr_t,
    }
    let Ok(root) = CString::new(root.as_os_str().as_bytes()) else {
        return true;
    };
    let mut disk = MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: the path ends with a zero, and the structure is ours and only
    // read once it is filled.
    let disk = unsafe {
        if libc::statfs(root.as_ptr(), disk.as_mut_ptr()) != 0 {
            return true;
        }
        disk.assume_init()
    };
    // SAFETY: numbers alone, for which zero will do.
    let (mut ask, mut said) = unsafe { std::mem::zeroed::<(libc::attrlist, Said)>() };
    ask.bitmapcount = libc::ATTR_BIT_MAP_COUNT;
    ask.volattr = libc::ATTR_VOL_INFO | libc::ATTR_VOL_CAPABILITIES;
    // SAFETY: it reads the path, which ends with a zero, and `ask`, and
    // writes no more than it is told that `said` holds. Only the folder that
    // the disk shows as can be asked.
    let failed = unsafe {
        let (ask, to) = ((&raw mut ask).cast(), (&raw mut said).cast());
        libc::getattrlist(disk.f_mntonname.as_ptr(), ask, to, size_of::<Said>(), 0) != 0
    };
    let format = libc::VOL_CAPABILITIES_FORMAT;
    let known = said.all.valid[format] & said.all.capabilities[format];
    failed || known & libc::VOL_CAP_FMT_NO_PERMISSIONS == 0
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn kept_at(_root: &Path) -> bool {
    !cfg!(windows)
}

/// The same by how Linux has the disk there.
#[cfg(any(target_os = "linux", test))]
fn kept_by(disk: &crate::mounts::Mount) -> bool {
    /// Give every file on a mount the same permissions. FAT and exFAT always
    /// say one, and a share only where its server knows no permissions.
    const FOR_ALL: [&str; 3] = ["fmask=", "fmode=", "file_mode="];
    let mut each = disk.options.split([',', ';']);
    match &*disk.kind {
        // NTFS. That it was told to keep them shows nowhere.
        "ntfs" | "fuseblk" => false,
        // A drive of Windows in WSL.
        "9p" if disk.options.contains("aname=drvfs") => each.any(|o| o == "metadata"),
        _ => !each.any(|o| FOR_ALL.iter().any(|f| o.starts_with(f))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mount_tells_whether_its_files_keep_the_bit() {
        let mounts = r"
24 1 8:2 / / rw,relatime shared:1 - ext4 /dev/sda2 rw,errors=remount-ro
90 24 8:17 / /media/ana/STICK rw,nosuid,nodev shared:50 - vfat /dev/sdb1 rw,uid=1000,fmask=0022,dmask=0022,showexec
91 24 8:33 / /media/ana/My\040disk rw,nosuid shared:51 - exfat /dev/sdc1 rw,uid=1000,fmask=0022,dmask=0022
92 24 8:49 / /media/ana/Data rw,nosuid shared:52 - fuseblk /dev/sdd1 rw,user_id=0,default_permissions
93 24 0:60 / /mnt/nas rw,relatime shared:53 - cifs //nas/work rw,vers=3.1.1,file_mode=0755,dir_mode=0755
94 24 0:61 / /mnt/unix rw,relatime shared:54 - cifs //nas/unix rw,vers=1.0,unix
95 24 0:62 / /mnt/c rw,noatime - 9p C:\134 rw,aname=drvfs;path=C:\;uid=1000;gid=1000,cache=0x5
96 24 0:63 / /mnt/d rw,noatime - 9p D:\134 rw,aname=drvfs;path=D:\;metadata;umask=22,cache=0x5
97 24 0:64 / /mnt/mac rw,relatime - hfsplus /dev/sde2 rw,umask=22,uid=0,gid=0";
        let keeps = |device| crate::mounts::find(mounts, device).map(|m| kept_by(&m));
        let kept = ["8:2", "0:61", "0:63", "0:64"];
        let not = ["8:17", "8:33", "8:49", "0:60", "0:62"];
        assert_eq!(kept.map(keeps), [Some(true); 4]);
        assert_eq!(not.map(keeps), [Some(false); 5]);
        assert_eq!(keeps("9:9"), None);
    }

    /// Tests run on a disk of the system's own.
    #[test]
    fn a_disk_of_the_system_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(kept_at(dir.path()), cfg!(unix));
        assert_eq!(kept_at(&dir.path().join("gone")), cfg!(unix));
    }
}
