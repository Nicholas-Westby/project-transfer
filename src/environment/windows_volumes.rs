//! The volumes that have a letter on Windows.

use super::registry::wide;
use super::{Fact, HERE, fact, on_the_network, volume};
use std::path::{Component, Path, Prefix};
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};
use windows_sys::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SetThreadErrorMode};

// What `GetDriveTypeW` answers.
const REMOVABLE: u32 = 2;
const FIXED: u32 = 3;
const REMOTE: u32 = 4;
const RAM_DISK: u32 = 6;

pub fn volumes(here: Option<&Path>) -> Vec<Fact> {
    // SAFETY: it takes nothing and returns a number.
    let there = unsafe { GetLogicalDrives() };
    let letters = (0..26u8).filter(|n| there & (1 << n) != 0);
    let on = here.and_then(letter);
    let mut all: Vec<Fact> = letters.filter_map(|n| one(b'A' + n, on)).collect();
    if here.is_some_and(shared) {
        // Its path would name the other computer.
        all.push(fact("A shared folder", on_the_network(true)));
    }
    all
}

/// Whether `folder` is on another computer. That computer isn't asked.
pub fn on_network(folder: &Path) -> bool {
    shared(folder) || letter(folder).is_some_and(|letter| kind(letter) == REMOTE)
}

/// Whether `path` is one that begins with another computer's name.
fn shared(path: &Path) -> bool {
    let first = path.components().next();
    let Some(Component::Prefix(p)) = first else {
        return false;
    };
    matches!(p.kind(), Prefix::UNC(..) | Prefix::VerbatimUNC(..))
}

/// The letter of the volume that `path` is on.
fn letter(path: &Path) -> Option<u8> {
    match path.components().next()? {
        Component::Prefix(p) => match p.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => Some(letter),
            _ => None,
        },
        _ => None,
    }
    .map(|l| l.to_ascii_uppercase())
}

/// What `GetDriveTypeW` answers for the volume `letter`.
fn kind(letter: u8) -> u32 {
    let root = wide(&format!("{}:\\", char::from(letter)));
    // SAFETY: the path ends with a zero. It asks no other computer.
    unsafe { GetDriveTypeW(root.as_ptr()) }
}

fn one(letter: u8, here: Option<u8>) -> Option<Fact> {
    let name = format!("{}:", char::from(letter));
    let root = wide(&format!("{name}\\"));
    match kind(letter) {
        FIXED | REMOVABLE | RAM_DISK => {}
        REMOTE => return Some(fact(&name, on_the_network(here == Some(letter)))),
        _ => return None,
    }
    let (mut label, mut system) = ([0u16; 261], [0u16; 261]);
    let (mut free, mut all, mut before) = (0u64, 0u64, 0);
    let null = std::ptr::null_mut();
    // SAFETY: the buffers are ours, with the sizes given, and what isn't
    // asked for may be null. Without the first call, Windows would show a
    // window about a card reader that has no card in it.
    let there = unsafe {
        SetThreadErrorMode(SEM_FAILCRITICALERRORS, &mut before);
        let (label, system) = (label.as_mut_ptr(), system.as_mut_ptr());
        let named = GetVolumeInformationW(root.as_ptr(), label, 261, null, null, null, system, 261);
        let sized = GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut all, null.cast());
        SetThreadErrorMode(before, std::ptr::null_mut());
        named != 0 && sized != 0
    };
    if !there {
        return None;
    }
    let (label, system) = (ended(&label), ended(&system));
    let mine = if here == Some(letter) { HERE } else { "" };
    let named = match label.is_empty() {
        true => name,
        false => format!("{name} {label}"),
    };
    Some(fact(&named, volume(&system, all, free, &[mine])))
}

fn ended(text: &[u16]) -> String {
    let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_of_a_folder_goes_by_its_letter() {
        assert_eq!(letter(Path::new(r"c:\dev\garden")), Some(b'C'));
        assert_eq!(letter(Path::new(r"\\?\D:\dev")), Some(b'D'));
        assert_eq!(letter(Path::new(r"\\server\share\dev")), None);
        assert_eq!(letter(Path::new("dev")), None);
        for (path, is) in [
            (r"\\server\share\dev", true),
            (r"\\?\UNC\server\share\dev", true),
            // A letter that no volume has, and one of this computer's.
            (r"~:\dev", false),
            (r"c:\dev\garden", false),
            ("dev", false),
        ] {
            assert_eq!(shared(Path::new(path)), is, "{path}");
        }
    }

    #[test]
    fn a_shared_folder_is_told_without_the_name_of_its_computer() {
        let all = volumes(Some(Path::new(r"\\studio\plans\garden")));
        let (name, said) = all.last().unwrap();
        assert_eq!(name, "A shared folder");
        assert_eq!(said, "on the network, holds the current folder");
        assert_eq!(all.iter().filter(|(_, v)| v.contains(HERE)).count(), 1);
    }

    #[test]
    fn the_one_that_windows_is_on_is_there() {
        let windows = std::env::var_os("SystemRoot").unwrap();
        let all = volumes(Some(Path::new(&windows)));
        let own = all.iter().find(|(_, v)| v.contains(HERE)).unwrap();
        assert!(
            own.1.starts_with("NTFS, ") && own.1.contains(" free"),
            "{own:?}"
        );
    }
}
