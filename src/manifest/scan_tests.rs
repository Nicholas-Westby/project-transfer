use super::*;
use crate::ignore_rules::{DEFAULT_IGNORES, IgnoreSpec};
use crate::manifest::Kind;

fn matcher() -> Matcher {
    Matcher::new(&IgnoreSpec {
        patterns: DEFAULT_IGNORES.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    })
    .unwrap()
}

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

#[test]
fn missing_root_is_empty() {
    let t = tempfile::tempdir().unwrap();
    let m = scan(&t.path().join("nope"), &matcher(), false).unwrap();
    assert_eq!(m, Manifest::default());
}

#[test]
fn lists_files_and_empty_dirs_sorted() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), "src/main.rs", "fn main(){}");
    std::fs::create_dir(t.path().join("empty")).unwrap();
    let m = scan(t.path(), &matcher(), false).unwrap();
    let rels: Vec<_> = m.entries.iter().map(|e| e.rel.as_str()).collect();
    assert_eq!(rels, ["empty", "src", "src/main.rs"]);
    assert_eq!(m.entries[0].kind, Kind::Dir);
    match &m.entries[2].kind {
        Kind::File { size, mtime_ms, .. } => {
            assert_eq!(*size, 11);
            assert!(*mtime_ms > 0);
        }
        k => panic!("{k:?}"),
    }
}

/// What the system or this app drops in a folder by itself is left out
/// like the rest of the ignore list, and counted apart: nobody made it.
#[test]
fn what_drops_into_a_folder_by_itself_is_counted_apart() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), "a/keep.txt", "k");
    write(t.path(), "a/.DS_Store", "Finder's");
    write(t.path(), "a/sub/Thumbs.db", "Explorer's");
    write(t.path(), "a/sub/half.txt.pt-tmp", "a transfer's");
    write(t.path(), "a/sub/build.log", "made here");
    let with = |patterns: &[&str]| {
        let spec = IgnoreSpec {
            patterns: patterns.iter().map(|p| p.to_string()).collect(),
            ..Default::default()
        };
        scan(t.path(), &Matcher::new(&spec).unwrap(), false).unwrap()
    };
    let m = with(&[".DS_Store", "Thumbs.db", "*.pt-tmp", "*.log"]);
    let counts = |of: &BTreeMap<String, u64>| ["", "a", "a/sub"].map(|d| of.get(d).copied());
    assert_eq!(counts(&m.ignored_in_dir), [Some(4), Some(4), Some(3)]);
    assert_eq!(counts(&m.clutter_in_dir), [Some(3), Some(3), Some(2)]);
    // A file the ignore list doesn't leave out is a file like any other.
    // A transfer's half-written file is always left out.
    let m = with(&["*.log"]);
    let rels: Vec<_> = m.entries.iter().map(|e| e.rel.as_str()).collect();
    assert_eq!(
        rels,
        ["a", "a/.DS_Store", "a/keep.txt", "a/sub", "a/sub/Thumbs.db"]
    );
    assert_eq!(counts(&m.ignored_in_dir), [Some(2), Some(2), Some(2)]);
    assert_eq!(counts(&m.clutter_in_dir), [Some(1), Some(1), Some(1)]);
}

#[test]
fn ignored_files_are_counted_and_ignored_folders_named() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), "a/keep.txt", "k");
    write(t.path(), "a/node_modules/x/1.js", "1");
    write(t.path(), "a/node_modules/2.js", "2");
    write(t.path(), "a/.DS_Store", "d");
    write(t.path(), "b/.DS_Store", "d");
    write(t.path(), "b/target/debug/app", "x");
    let m = scan(t.path(), &matcher(), false).unwrap();
    let rels: Vec<_> = m.entries.iter().map(|e| e.rel.as_str()).collect();
    assert_eq!(rels, ["a", "a/keep.txt", "b"]);
    assert_eq!(m.ignored_dirs, ["a/node_modules", "b/target"]);
    // What the named folders hold is counted only when a removal needs it.
    assert_eq!(m.ignored_in_dir.get("a"), Some(&1));
    assert_eq!(m.ignored_in_dir.get("b"), Some(&1));
    assert_eq!(m.ignored_in_dir.get(""), Some(&2));
    assert!(!m.ignored_in_dir.contains_key("a/node_modules"));
}

/// Walking an ignored folder only to count its files cost seconds per
/// preview on a large project, and one unreadable folder in it failed the
/// scan.
#[cfg(unix)]
#[test]
fn a_scan_never_reads_inside_an_ignored_folder() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    write(t.path(), "node_modules/locked/x.js", "x");
    write(t.path(), "src/main.rs", "fn main(){}");
    let locked = t.path().join("node_modules/locked");
    let mode = |m| std::fs::Permissions::from_mode(m);
    std::fs::set_permissions(&locked, mode(0o000)).unwrap();
    let m = scan(t.path(), &matcher(), false);
    std::fs::set_permissions(&locked, mode(0o755)).unwrap();
    assert_eq!(m.unwrap().ignored_dirs, ["node_modules"]);
}

#[test]
fn leftover_temp_files_are_noted_where_they_are_on_disk() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), "src/main.rs", "fn main(){}");
    write(t.path(), "src/main.rs.0a1b2c3d.pt-tmp", "half");
    write(t.path(), "node_modules/x.js.0a1b2c3d.pt-tmp", "half");
    let m = scan(t.path(), &matcher(), false).unwrap();
    assert_eq!(m.leftovers, [t.path().join("src/main.rs.0a1b2c3d.pt-tmp")]);
    let rels: Vec<_> = m.entries.iter().map(|e| e.rel.as_str()).collect();
    assert_eq!(rels, ["src", "src/main.rs"]);
}

#[test]
fn gitignore_files_are_not_read() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), ".gitignore", "secret.txt\n");
    write(t.path(), "secret.txt", "s");
    let m = scan(t.path(), &matcher(), false).unwrap();
    assert!(m.entries.iter().any(|e| e.rel == "secret.txt"));
}

#[cfg(unix)]
#[test]
fn symlinks_are_recorded_not_followed() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    write(t.path(), "real/f.txt", "x");
    std::os::unix::fs::symlink("real", t.path().join("link")).unwrap();
    write(t.path(), "run.sh", "#!/bin/sh");
    std::fs::set_permissions(
        t.path().join("run.sh"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let m = scan(t.path(), &matcher(), false).unwrap();
    let link = m.entries.iter().find(|e| e.rel == "link").unwrap();
    assert_eq!(
        link.kind,
        Kind::Symlink {
            target: "real".into()
        }
    );
    assert!(!m.entries.iter().any(|e| e.rel == "link/f.txt"));
    let sh = m.entries.iter().find(|e| e.rel == "run.sh").unwrap();
    assert!(matches!(sh.kind, Kind::File { exec: true, .. }));
}

/// Programs make them for themselves. One that was listed as a file kept a
/// transfer waiting for good: whoever opens a pipe waits until someone
/// writes to it.
#[cfg(unix)]
#[test]
fn a_pipe_or_a_socket_is_no_file() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), "a/plan.md", "one");
    let at = |name| t.path().join("a").join(name);
    let pipe = std::ffi::CString::new(at("pipe").to_str().unwrap()).unwrap();
    // SAFETY: it reads the path, which ends with a zero.
    assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }, 0);
    let _socket = std::os::unix::net::UnixListener::bind(at("socket")).unwrap();
    let m = scan(t.path(), &matcher(), false).unwrap();
    let rels: Vec<_> = m.entries.iter().map(|e| e.rel.as_str()).collect();
    assert_eq!(rels, ["a", "a/plan.md"]);
    // They go with their folder, as what is ignored does.
    assert_eq!(m.ignored_in_dir.get("a"), Some(&2));
}

/// A folder and a file in it, both stored decomposed, are listed as stored
/// unless the scan composes, and then by their composed names, so the
/// file's path is built on the composed folder name.
#[cfg(target_os = "macos")]
#[test]
fn decomposed_folders_and_files_are_composed_only_when_asked() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), "Cafe\u{301}/menu\u{301}.md", "soup");
    let rels = |compose| {
        let m = scan(t.path(), &matcher(), compose).unwrap();
        m.entries.into_iter().map(|e| e.rel).collect::<Vec<_>>()
    };
    assert_eq!(rels(false), ["Cafe\u{301}", "Cafe\u{301}/menu\u{301}.md"]);
    assert_eq!(rels(true), ["Caf\u{e9}", "Caf\u{e9}/men\u{fa}.md"]);
}

#[test]
fn a_name_windows_will_not_open_is_said_with_its_place() {
    use std::io::{Error, ErrorKind};
    let gone = || Error::from(ErrorKind::NotFound);
    let said = |rel, name, e, windows| format!("{:#}", unopened(rel, name, e, windows));
    assert_eq!(
        said("src", "trail.", gone(), true),
        "`src/trail.` ends with a dot or a space, a name that Windows programs can't open. \
         Rename or remove it."
    );
    assert!(said("", "space ", gone(), true).starts_with("`space ` ends with"));
    // Any other system opens such a name, and any other failure or name
    // is said as the system says it.
    let plain = gone().to_string();
    assert_eq!(said("", "trail.", gone(), false), plain);
    assert_eq!(said("", "trail", gone(), true), plain);
    let denied = || Error::from(ErrorKind::PermissionDenied);
    assert_eq!(said("", "trail.", denied(), true), denied().to_string());
}

/// Made the way another system's tools make one, by the form of path
/// that Windows takes as it is.
#[cfg(windows)]
#[test]
fn a_scan_names_the_file_whose_name_windows_will_not_open() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), "src/main.rs", "fn main(){}");
    let odd = format!(r"\\?\{}\src\trail.", t.path().display());
    std::fs::write(&odd, "x").unwrap();
    let failed = scan(t.path(), &matcher(), false).unwrap_err();
    let which = failed.downcast_ref::<Unopenable>().map(|u| u.0.as_str());
    assert_eq!(which, Some("src/trail."), "{failed:#}");
    std::fs::remove_file(&odd).unwrap();
    assert!(scan(t.path(), &matcher(), false).is_ok());
}

/// A name that isn't UTF-8 can't travel, so it is never listed as an entry,
/// which another computer would ask for or remove by a name that reaches
/// nothing. What it holds counts as ignored, since it goes with its folder.
#[cfg(target_os = "linux")]
#[test]
fn names_that_are_not_utf8_are_noted_apart() {
    use std::os::unix::ffi::OsStrExt;
    let t = tempfile::tempdir().unwrap();
    let raw = |bytes: &[u8]| t.path().join(std::ffi::OsStr::from_bytes(bytes));
    write(t.path(), "src/main.rs", "fn main(){}");
    std::fs::write(raw(b"src/caf\xe9.txt"), "latin-1").unwrap();
    std::fs::create_dir(raw(b"d\xe9j\xe0")).unwrap();
    std::fs::write(raw(b"d\xe9j\xe0/a"), "a").unwrap();
    std::fs::write(raw(b"d\xe9j\xe0/b"), "b").unwrap();
    let m = scan(t.path(), &matcher(), false).unwrap();
    let rels: Vec<_> = m.entries.iter().map(|e| e.rel.as_str()).collect();
    assert_eq!(rels, ["src", "src/main.rs"]);
    assert_eq!(m.not_utf8, ["d\u{fffd}j\u{fffd}", "src/caf\u{fffd}.txt"]);
    assert_eq!(m.ignored_in_dir.get(""), Some(&3));
    assert_eq!(m.ignored_in_dir.get("src"), Some(&1));
}

#[test]
fn hash_is_blake3_hex() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), "f", "hello");
    assert_eq!(
        hash_file(&t.path().join("f")).unwrap(),
        blake3::hash(b"hello").to_hex().to_string()
    );
}

#[path = "condition_tests.rs"]
mod conditions;
