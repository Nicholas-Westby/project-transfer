//! Macs and Windows PCs usually ignore case in names, and a name keeps the
//! case it was first written in: writing `README.md` over `readme.md`
//! changes the file but not its name. A name changed only in case on the
//! other computer would never arrive, and every transfer would show it again.

use crate::plain::fold;
use std::ffi::OsStr;
use std::path::Path;
use tracing::{info, warn};
use unicode_normalization::UnicodeNormalization;

/// Renames what is at `path` to the case `path` spells it in, when the disk
/// holds it under a name differing only by case. `path` must not be a link,
/// which finding the name on disk would follow.
pub(super) fn match_case(path: &Path) {
    let (Some(asked), Ok(real)) = (path.file_name(), std::fs::canonicalize(path)) else {
        return;
    };
    let Some(held) = real.file_name() else {
        return;
    };
    // Only case: a Mac also opens a name by another Unicode spelling, and
    // the spelling it holds is kept on purpose. It lists the name composed to
    // a computer that isn't a Mac, so case is told by that.
    let composed = |name: &OsStr| name.to_string_lossy().nfc().collect::<String>();
    let (is, asks) = (composed(held), composed(asked));
    if is == asks || is.to_lowercase() != asks.to_lowercase() {
        return;
    }
    let from = path.with_file_name(held);
    match std::fs::rename(&from, path) {
        Ok(()) => info!(
            "renamed {} to {asked:?}, as the copy sent spells it",
            from.display()
        ),
        // The content arrived; only the case is off, so the transfer goes on.
        Err(e) => warn!("could not rename {} to {asked:?}: {e}", from.display()),
    }
}

/// Gives what the disk holds at `path` the name `now`, where a Mac's disk
/// takes the two for one: with accents spelled another way, or "ss" for "ß".
/// The other computer has it under `now` alone and says that the old spelling
/// goes, or every check would list the two as a file that is new and one that
/// was removed.
pub(super) fn match_accents(path: &Path, now: &OsStr) {
    let (Some(old), Some(dir)) = (path.file_name(), path.parent()) else {
        return;
    };
    let same = fold(&old.to_string_lossy()) == fold(&now.to_string_lossy());
    let held = |name: &OsStr| {
        let listed = std::fs::read_dir(dir).into_iter().flatten().flatten();
        listed.map(|e| e.file_name()).any(|n| n == name)
    };
    if old == now || !same || !held(old) || held(now) {
        return;
    }
    match std::fs::rename(path, dir.join(now)) {
        Ok(()) => info!("renamed {} to {now:?}, as sent", path.display()),
        Err(e) => warn!("could not rename {} to {now:?}: {e}", path.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_differing_only_by_case_takes_the_case_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("readme.md"), "r").unwrap();
        let asked = dir.path().join("README.md");
        if !asked.exists() {
            return; // This disk tells case apart.
        }
        match_case(&asked);
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["README.md"]);
    }

    #[test]
    fn another_spelling_of_the_same_letters_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let decomposed = "soldu\u{301}.jpg";
        std::fs::write(dir.path().join(decomposed), "s").unwrap();
        let composed = dir.path().join("sold\u{fa}.jpg");
        match_case(&composed);
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, [decomposed]);
    }

    /// The other computer is told the name composed, and that its case
    /// changed, so the old name has no line of its own to go by.
    #[test]
    fn a_name_takes_another_case_however_its_accents_are_stored() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("E\u{301}te\u{301}.txt"), "s").unwrap();
        let asked = "\u{e9}t\u{e9}.txt";
        if !dir.path().join(asked).exists() {
            return; // Only a Mac's disk takes the two for one.
        }
        match_case(&dir.path().join(asked));
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, [asked]);
    }
}
