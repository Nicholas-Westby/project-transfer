use super::super::{Kind, Manifest, scan_with};
use super::*;
use crate::ignore_rules::{IgnoreSpec, Matcher};
use std::fs;
use std::io::Write;
use std::path::Path;

fn scanned(root: &Path, reads: Reads) -> Manifest {
    let spec = IgnoreSpec {
        patterns: vec!["target/".into()],
        ..Default::default()
    };
    scan_with(root, &Matcher::new(&spec).unwrap(), false, None, reads).unwrap()
}

fn size(m: &Manifest) -> u64 {
    match m.entries[0].kind {
        Kind::File { size, .. } => size,
        ref other => panic!("{other:?}"),
    }
}

#[test]
fn a_folders_list_has_what_its_files_say() {
    let t = tempfile::tempdir().unwrap();
    for (rel, text) in [
        ("plan.md", "one"),
        ("empty.txt", ""),
        ("notes/deep/a.md", "a longer one"),
        ("target/debug/out.o", "o"),
    ] {
        let path = t.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink("plan.md", t.path().join("link.md")).unwrap();
    let files = scanned(t.path(), Reads::Files);
    assert!(files.entries.len() > 4, "{files:?}");
    assert_eq!(files.ignored_dirs, ["target"]);
    assert_eq!(scanned(t.path(), Reads::Lists), files);
}

/// As a log is written. On Windows a scan by the lists doesn't see that, and
/// one that opens the files has to say so.
#[test]
fn a_scan_says_where_a_list_is_behind() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("log.txt");
    fs::write(&path, "one line").unwrap();
    assert!(!scanned(t.path(), Reads::Files).behind);
    let mut open = fs::File::options().append(true).open(&path).unwrap();
    let mut long = 8;
    // A program that looks at the file in between, as a virus scanner does,
    // brings the list up to date.
    let told = (0..100).any(|_| {
        open.write_all(b" and more").unwrap();
        long += 9;
        let listed = size(&scanned(t.path(), Reads::Lists));
        let files = scanned(t.path(), Reads::Files);
        assert_eq!(size(&files), long);
        files.behind == (listed != long)
    });
    assert!(told);
    drop(open);
    assert_eq!(size(&scanned(t.path(), Reads::Lists)), long);
    assert!(!scanned(t.path(), Reads::Files).behind);
}
