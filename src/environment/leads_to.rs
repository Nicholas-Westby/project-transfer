//! Whether a folder is on a volume of another computer, by the way to it: a
//! link in a home folder can lead to one, which the path alone doesn't say.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Follows `folder` from the top as the system would, and stops at the first
/// step that is `far`: only links before it are read, as a computer that is
/// away keeps whoever looks into its volume waiting.
pub fn leads_to(folder: &Path, far: impl Fn(&Path) -> bool) -> bool {
    // The next step comes last.
    let steps = |p: &Path| -> Vec<OsString> {
        let all = p.components().rev();
        all.map(|c| c.as_os_str().to_owned()).collect()
    };
    let mut left = steps(folder);
    let mut at = PathBuf::new();
    // As many as the system follows: a ring of them has no end.
    let mut links = 32;
    while let Some(step) = left.pop() {
        if step == ".." {
            at.pop();
        } else {
            // The first one, `/`, takes the place of all before it.
            at.push(step);
        }
        if far(&at) {
            return true;
        }
        if let Ok(to) = std::fs::read_link(&at) {
            if links == 0 {
                return false;
            }
            links -= 1;
            at.pop();
            left.extend(steps(&to));
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_of_another_computer_is_known_by_the_way_to_it() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        // The system lists volumes by where they are, and a link leads here.
        let real = dir.path().canonicalize().unwrap();
        let at = |name: &str| real.join(name);
        std::fs::create_dir_all(at("here/bin")).unwrap();
        std::fs::create_dir(at("share")).unwrap();
        for (to, link) in [
            ("../share/bin", "here/tools"),
            ("tools/more", "here/further"),
            ("bin", "here/own"),
            ("ring", "here/ring"),
            // Whoever sees this one has looked into the volume.
            ("../here/bin", "share/back"),
        ] {
            symlink(to, at(link)).unwrap();
        }
        symlink(at("share"), at("whole")).unwrap();
        let far = |name: &str| leads_to(&at(name), |p| p == at("share"));
        for name in ["share", "share/bin", "here/../share/bin", "share/back"] {
            assert!(far(name), "{name}");
        }
        for name in ["here/tools", "here/further", "whole/bin"] {
            assert!(far(name), "{name}, by a link");
        }
        for name in [
            "here/bin",
            "here/own",
            "shared/bin",
            "here/none",
            "here/ring",
        ] {
            assert!(!far(name), "{name}");
        }
    }
}
