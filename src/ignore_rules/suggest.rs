//! A bounded sample for the path field. Editors sample on a worker for
//! the text typed so far. Previews use only the original two scans.
use crate::manifest::{Kind, Manifest};
use crate::transfer::{safe_join, validate_rel};
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

/// As many paths as one answer holds.
const LIMIT: usize = 4096;
/// As many directories as are opened for them, and as many names as are
/// read: the work an answer may take, however few names have the text.
const DIRS: usize = 2048;
const READ: usize = 131_072;
/// As many names as one directory is read for, to find how it lists a
/// typed one.
const NAMES: usize = 65_536;

pub(crate) fn usable(path: &str) -> bool {
    path.len() <= 1024
        && path.trim() == path
        && !path
            .chars()
            .any(|c| c.is_control() || crate::proposals::shows_nothing(c))
        && validate_rel(path).is_ok()
}

pub fn pair(a: &Manifest, b: &Manifest) -> Vec<String> {
    let mut paths = BTreeSet::new();
    for scan in [a, b] {
        let skipped = scan.ignored_dirs.iter().map(|dir| (dir, true));
        let included = scan.entries.iter().map(|e| (&e.rel, e.kind == Kind::Dir));
        for (path, dir) in skipped.chain(included).take(LIMIT / 2) {
            if usable(path) {
                paths.insert(if dir {
                    format!("{path}/")
                } else {
                    path.clone()
                });
            }
        }
    }
    paths.into_iter().collect()
}

/// The name `dir` lists for `typed`: that very name, or failing that one
/// that differs only in case, the first of them in order. A disk that
/// ignores case opens `SRC` for `src`, but rules and scans go by the name
/// as it is listed, so a suggestion must too.
fn listed(dir: &Path, typed: &str) -> Option<String> {
    let folded = typed.to_lowercase();
    let mut loose: Option<String> = None;
    for item in dir.read_dir().ok()?.take(NAMES).flatten() {
        let Ok(name) = item.file_name().into_string() else {
            continue;
        };
        if name == typed {
            return Some(name);
        }
        if name.to_lowercase() == folded && loose.as_ref().is_none_or(|l| name < *l) {
            loose = Some(name);
        }
    }
    loose
}

/// The directory `prefix` names under `root`, and the prefix as the
/// directories on the way list it.
fn start(root: &Path, prefix: &str) -> Option<(PathBuf, String)> {
    if prefix.is_empty() {
        return Some((root.to_owned(), String::new()));
    }
    validate_rel(prefix).ok()?;
    let mut dir = root.to_owned();
    let mut spelled: Vec<String> = Vec::new();
    for part in prefix.split('/') {
        let name = listed(&dir, part)?;
        dir.push(&name);
        spelled.push(name);
    }
    let spelled = spelled.join("/");
    // The typed prefix must pass the same ancestor checks as a transfer,
    // including on Windows.
    safe_join(root, &spelled).ok().map(|dir| (dir, spelled))
}

/// Paths for `typed`, the text in the field with `/` between its parts:
/// those in the directory it names before its last `/`, and below, that
/// have the text in them, whatever its case. That is what `best` keeps, so
/// a directory of any size is read for the name typed, not for its first
/// names. Siblings come before deep trees such as build output. `stale`
/// says that nobody waits for the answer any more.
pub fn local(root: &Path, typed: &str, stale: &dyn Fn() -> bool) -> Vec<String> {
    let prefix = typed.rsplit_once('/').map_or("", |(dir, _)| dir);
    let Some(start) = start(root, prefix) else {
        return vec![];
    };
    let wanted = typed.to_lowercase();
    let mut queue = VecDeque::from([start]);
    let mut paths = Vec::new();
    let mut read = 0;
    for _ in 0..DIRS {
        let Some((dir, parent)) = queue.pop_front() else {
            break;
        };
        // Only descend into real directories.
        if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            continue;
        }
        let Ok(entries) = dir.read_dir() else {
            continue;
        };
        let mut children = Vec::new();
        for item in entries {
            read += 1;
            if read > READ || stale() {
                return paths;
            }
            let Ok(item) = item else { continue };
            let Ok(name) = item.file_name().into_string() else {
                continue;
            };
            let mut path = if parent.is_empty() {
                name
            } else {
                format!("{parent}/{name}")
            };
            if !usable(&path) {
                continue;
            }
            if item.file_type().is_ok_and(|t| t.is_dir()) {
                children.push((item.path(), path.clone()));
                path.push('/');
            }
            if path.to_lowercase().contains(&wanted) {
                paths.push(path);
                if paths.len() == LIMIT {
                    return paths;
                }
            }
        }
        children.sort_by(|a, b| a.1.cmp(&b.1));
        queue.extend(children);
    }
    paths
}

pub fn normalized(input: &str) -> String {
    let path = input.trim().replace('\\', "/");
    path.strip_prefix('/').unwrap_or(&path).to_owned()
}

/// Prefer an exact filename, then names and paths beginning with the
/// input, then matches anywhere. Return the original case for checking.
pub fn best<'a>(query: &str, paths: impl Iterator<Item = &'a str>) -> Vec<String> {
    let query = normalized(query).to_lowercase();
    let mut best = BTreeSet::new();
    for path in paths {
        let lower = path.to_lowercase();
        if !lower.contains(&query) {
            continue;
        }
        let name = lower.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        let rank = if query.is_empty() || lower == query || name == query {
            0
        } else if lower.starts_with(&query) || name.starts_with(&query) {
            1
        } else {
            2
        };
        best.insert((
            rank,
            path.matches('/').count() - usize::from(path.ends_with('/')),
            path,
        ));
        if best.len() > 10 {
            best.pop_last();
        }
    }
    best.into_iter().map(|(_, _, p)| p.to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// The whole answer for `typed`, with someone waiting for it.
    fn all(root: &Path, typed: &str) -> Vec<String> {
        local(root, typed, &|| false)
    }

    #[test]
    fn sample_finds_nested_names_and_limits_results() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        fs::create_dir_all(root.join("src/App/bin")).unwrap();
        fs::write(root.join("src/App/bin/Test.dll"), "").unwrap();
        for n in 0..20 {
            fs::write(root.join(format!("test{n}")), "").unwrap();
        }
        let paths = all(root, "");
        let find = |q| best(q, paths.iter().map(String::as_str));
        assert_eq!(find("").len(), 10);
        assert_eq!(find("test").len(), 10);
        assert_eq!(find("test.dll"), ["src/App/bin/Test.dll"]);
        assert_eq!(find(r"\src\app\bi")[0], "src/App/bin/");
        assert!(all(root, "../").is_empty());
        assert_eq!(all(root, "src/App/bin/"), ["src/App/bin/Test.dll"]);
        // Only what has the text typed, which the field then puts in order.
        assert_eq!(all(root, "test.DLL"), ["src/App/bin/Test.dll"]);
        assert_eq!(
            all(root, "src/app/B"),
            ["src/App/bin/", "src/App/bin/Test.dll"]
        );
        assert!(all(root, "src/app/x").is_empty());
    }

    #[test]
    fn a_large_directory_is_read_to_its_end_for_the_name_typed() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        fs::create_dir_all(root.join("many/files")).unwrap();
        fs::create_dir_all(root.join("many/zz-last")).unwrap();
        for n in 0..LIMIT + 500 {
            fs::write(root.join(format!("many/files/f{n:04}")), "").unwrap();
        }
        fs::write(root.join("many/zz-last/needle.txt"), "").unwrap();
        // More names than an answer holds, in whatever order the disk
        // lists them: each is found by typing it.
        assert_eq!(all(root, "").len(), LIMIT);
        for name in ["f0000", "f2048", "f4595"] {
            let typed = format!("many/files/{name}");
            assert_eq!(all(root, &typed), std::slice::from_ref(&typed), "{name}");
        }
        assert_eq!(all(root, "needle"), ["many/zz-last/needle.txt"]);
        // Nobody waits for an answer whose text has changed since.
        assert!(local(root, "", &|| true).is_empty());
    }

    #[test]
    fn a_typed_folder_is_suggested_as_its_directory_lists_it() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        fs::create_dir_all(root.join("src/Generated")).unwrap();
        fs::write(root.join("src/Generated/schema.rs"), "").unwrap();
        // On a disk that ignores case, `SRC` opens `src`; rules know only `src`.
        assert_eq!(
            all(root, "SRC/"),
            ["src/Generated/", "src/Generated/schema.rs"]
        );
        assert_eq!(all(root, "SRC/generated/"), ["src/Generated/schema.rs"]);
        assert!(all(root, "SRC/missing/").is_empty());
        assert!(all(root, "src/Generated/schema.rs/").is_empty());
    }

    /// Only a disk that tells cases apart holds both names.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_typed_as_listed_wins_over_one_in_another_case() {
        let d = tempfile::tempdir().unwrap();
        for dir in ["Docs", "docs", "DOCS"] {
            fs::create_dir(d.path().join(dir)).unwrap();
            fs::write(d.path().join(dir).join(format!("in-{dir}")), "").unwrap();
        }
        assert_eq!(all(d.path(), "docs/"), ["docs/in-docs"]);
        assert_eq!(all(d.path(), "dOCS/"), ["DOCS/in-DOCS"]);
    }

    #[cfg(unix)]
    #[test]
    fn no_suggestions_from_outside_the_folder() {
        let d = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("private"), "").unwrap();
        std::os::unix::fs::symlink(outside.path(), d.path().join("link")).unwrap();
        assert_eq!(all(d.path(), ""), ["link"]);
        assert!(all(d.path(), "link/").is_empty());
    }
}
