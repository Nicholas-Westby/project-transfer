//! The app menu is shared by all installs for the same user. Don't take
//! it from a working copy, or overwrite an entry we can't interpret.

use super::exec_arg;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(super) fn replace(launcher: &Path, target: &Path) -> bool {
    let entry = match std::fs::read_to_string(launcher) {
        Ok(s) => s,
        Err(e) => return e.kind() == ErrorKind::NotFound,
    };
    let Some(was) = program(&entry) else {
        return false;
    };
    was == target || matches!(was.try_exists(), Ok(false))
}

/// Undo the quoting of the single path written by exec_arg. Accept it
/// only if it round-trips, so arguments and desktop field codes can't
/// turn a working entry into a path that looks like it has gone away.
fn program(entry: &str) -> Option<PathBuf> {
    let mut group = entry.lines().skip_while(|line| *line != "[Desktop Entry]");
    group.next()?;
    let mut commands = group
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.strip_prefix("Exec="));
    let arg = commands.next()?;
    if commands.next().is_some() {
        return None;
    }
    let quoted = arg.strip_prefix('"')?.strip_suffix('"')?;
    let mut chars = quoted.chars();
    let mut path = String::new();
    while let Some(c) = chars.next() {
        path.push(match c {
            '%' => chars.next()?,
            '\\' => {
                chars.next()?;
                match chars.next()? {
                    '\\' => chars.next()?,
                    c => c,
                }
            }
            c => c,
        });
    }
    (Path::new(&path).has_root() && exec_arg(&path) == arg).then(|| path.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linux::desktop_entry;

    #[test]
    fn only_a_missing_or_matching_copy_gives_up_the_launcher() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = dir.path().join("test.desktop");
        let first = dir.path().join("Bob's $100% project transfer");
        let second = dir.path().join("other");
        std::fs::write(&first, "first").unwrap();
        assert!(replace(&launcher, &second));
        std::fs::write(&launcher, desktop_entry(&first).unwrap()).unwrap();
        assert!(replace(&launcher, &first));
        assert!(!replace(&launcher, &second));
        std::fs::remove_file(first).unwrap();
        assert!(replace(&launcher, &second));
    }

    #[test]
    fn the_desktop_entries_we_write_round_trip() {
        let path = Path::new("/$user/it's 100%/a\\b/\"test\u{60}\"/project-transfer");
        let entry = desktop_entry(path).unwrap();
        assert_eq!(program(&entry).as_deref(), Some(path));
    }

    #[test]
    fn keep_unfamiliar_or_unreadable_entries() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = dir.path().join("test.desktop");
        for entry in [
            "",
            "Exec=\"/other\"",
            "[Desktop Entry]\nExec=\"/a\" \"b\"",
            "[Desktop Entry]\nExec=program %U",
            "[Desktop Entry]\nExec=\"relative\"",
        ] {
            std::fs::write(&launcher, entry).unwrap();
            assert!(!replace(&launcher, &dir.path().join("new")));
        }
        assert!(!replace(dir.path(), &launcher));
    }
}
