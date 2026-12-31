//! The volumes of this Mac, by the system's own list of them. One of another
//! computer that can't be reached keeps whoever looks into it waiting, so
//! nothing here touches one.

use super::leads_to::leads_to;
use super::{Fact, HERE, fact, on_the_network, volume};
use std::ffi::CString;
use std::path::{Path, PathBuf};

pub fn volumes(here: Option<&Path>) -> Vec<Fact> {
    /// Where the part of the start volume is that isn't the system's own.
    const DATA: &str = "/System/Volumes/Data";
    let place = |m: &libc::statfs| match c_text(&m.f_mntonname) {
        at if at == DATA => "/".to_string(),
        at => at,
    };
    let all = mounted();
    let here = here.and_then(|h| holding(&all, h)).map(place);
    let mut facts = Vec::new();
    for m in &all {
        let at = c_text(&m.f_mntonname);
        let mine = here.as_deref() == Some(&*at);
        let Some(name) = called(&at, !has(m, libc::MNT_DONTBROWSE), mine) else {
            continue;
        };
        if !has(m, libc::MNT_LOCAL) {
            facts.push(fact(&name, on_the_network(mine)));
            continue;
        }
        let system = match c_text(&m.f_fstypename).as_str() {
            "apfs" => "APFS".into(),
            "hfs" => "HFS+".into(),
            "exfat" => "exFAT".into(),
            "msdos" => "FAT".into(),
            other => other.to_string(),
        };
        let block = u64::from(m.f_bsize);
        let (all, free) = (m.f_blocks * block, m.f_bavail * block);
        let cases = if by_case(&at) { "case-sensitive" } else { "" };
        let mine = if mine { HERE } else { "" };
        facts.push(fact(&name, volume(&system, all, free, &[cases, mine])));
    }
    facts
}

/// Whether `folder` is on a volume of another computer, or leads to one by a
/// link on its way, as `/home` does.
pub fn on_network(folder: &Path) -> bool {
    let all = mounted();
    leads_to(folder, |at| {
        holding(&all, at).is_some_and(|m| !has(m, libc::MNT_LOCAL))
    })
}

/// The volume of `all` that `path` is on.
fn holding<'a>(all: &'a [libc::statfs], path: &Path) -> Option<&'a libc::statfs> {
    let at = |m: &libc::statfs| c_text(&m.f_mntonname);
    let on = all.iter().filter(|m| path.starts_with(at(m)));
    on.max_by_key(|m| at(m).len())
}

fn has(m: &libc::statfs, flag: libc::c_int) -> bool {
    m.f_flags & flag as u32 != 0
}

/// What to call the volume at `at`. None for one that goes untold: Finder
/// doesn't show it (`browsed`), or it stands in a folder of somebody's. The
/// one with the current folder (`mine`) is always told, though not where it
/// is: that folder can have its user's name.
fn called(at: &str, browsed: bool, mine: bool) -> Option<String> {
    if at == "/" {
        return Some(start_volume().unwrap_or_else(|| "The start volume".into()));
    }
    let name = at.strip_prefix("/Volumes/").filter(|n| !n.contains('/'));
    match name {
        Some(name) if browsed || mine => Some(name.into()),
        None if mine => Some("Another volume".into()),
        _ => None,
    }
}

/// What is mounted, as the system last knew it: none is asked.
fn mounted() -> Vec<libc::statfs> {
    // SAFETY: without a buffer it only says how many there are.
    let n = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    // Room for one that comes meanwhile.
    let room = usize::try_from(n).unwrap_or_default() + 4;
    let mut all: Vec<libc::statfs> = Vec::with_capacity(room);
    let size = (room * size_of::<libc::statfs>()) as libc::c_int;
    // SAFETY: the buffer has room for `size` bytes, and only as many of the
    // structures count as were written.
    unsafe {
        let n = libc::getfsstat(all.as_mut_ptr(), size, libc::MNT_NOWAIT);
        all.set_len(usize::try_from(n).unwrap_or_default().min(room));
    }
    all
}

/// Whether two names that differ by case alone are two files at `at`.
fn by_case(at: &str) -> bool {
    let Ok(at) = CString::new(at) else {
        return false;
    };
    // SAFETY: the path ends with a zero.
    unsafe { libc::pathconf(at.as_ptr(), libc::_PC_CASE_SENSITIVE) == 1 }
}

/// What Finder calls the volume at `/`: the one that a link stands for.
fn start_volume() -> Option<String> {
    let all = std::fs::read_dir("/Volumes").ok()?.flatten();
    let mut links = all.filter(|e| e.file_type().is_ok_and(|t| t.is_symlink()));
    let is = |to: PathBuf| to == Path::new("/");
    let own = links.find(|e| std::fs::read_link(e.path()).is_ok_and(is))?;
    Some(own.file_name().to_string_lossy().into_owned())
}

fn c_text(text: &[libc::c_char]) -> String {
    let bytes: Vec<u8> = text
        .iter()
        .map(|c| *c as u8)
        .take_while(|c| *c != 0)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_volume_is_there_by_name() {
        let all = volumes(Some(Path::new("/Users")));
        let own = all.iter().find(|(_, v)| v.contains(HERE)).unwrap();
        assert!(own.1.starts_with("APFS, "), "{own:?}");
        assert!(!own.0.contains('/'), "{own:?}");
    }

    #[test]
    fn the_volume_of_the_current_folder_is_told_wherever_it_is() {
        let of = |at, browsed, mine| called(at, browsed, mine);
        assert_eq!(of("/Volumes/Seeds", true, false).unwrap(), "Seeds");
        assert_eq!(of("/Volumes/Seeds", true, true).unwrap(), "Seeds");
        assert!(!of("/", true, false).unwrap().contains('/'));
        // Of the system, or in a folder of somebody's.
        assert_eq!(of("/System/Volumes/VM", false, false), None);
        assert_eq!(of("/Users/ana/garden", true, false), None);
        // That folder's name can be a person's.
        for at in ["/Users/ana", "/Users/ana/garden", "/Volumes/ana/garden"] {
            for browsed in [true, false] {
                let name = of(at, browsed, true).expect(at);
                assert!(!name.contains("ana") && !name.contains('/'), "{name}");
            }
        }
    }

    #[test]
    fn this_macs_own_folders_are_not_on_the_network() {
        for own in ["/", "/usr/bin", "/dev"] {
            assert!(!on_network(Path::new(own)), "{own}");
        }
        // Each that the system has, such as the one for `/home`.
        for m in mounted().iter().filter(|m| !has(m, libc::MNT_LOCAL)) {
            let at = Path::new(&c_text(&m.f_mntonname)).join("some/bin");
            assert!(on_network(&at), "{at:?}");
        }
    }
}
