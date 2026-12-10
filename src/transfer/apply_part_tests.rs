//! Which failures say that part of a folder may be gone. Removing one
//! goes file by file; everything else a transfer does leaves what was
//! there until what takes its place is whole.
#![cfg(unix)]

use super::super::part_gone::part_gone;
use super::tests::names;
use super::*;
use std::os::unix::fs::PermissionsExt;

fn allow(dir: &Path, mode: u32) {
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// A folder at `dir` with a file, and a subfolder nothing can be removed
/// from until it is allowed again. Returns the subfolder.
fn stuck(dir: &Path) -> PathBuf {
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(dir.join("a.md"), "a").unwrap();
    std::fs::write(sub.join("b.md"), "b").unwrap();
    allow(&sub, 0o555);
    sub
}

#[test]
fn a_failure_while_a_folder_goes_says_some_of_it_may_be_gone() {
    let t = tempfile::tempdir().unwrap();
    let a = Applier::new(t.path().to_path_buf());
    for how in ["a file", "a link", "a removal"] {
        let sub = stuck(&t.path().join(how));
        let err = match how {
            "a file" => {
                let mut p = a.begin_file(how).unwrap();
                p.write(b"new").unwrap();
                p.finish(1000, None).unwrap_err()
            }
            "a link" => a.make_symlink(how, "elsewhere").unwrap_err(),
            _ => a.remove(how, true).unwrap_err(),
        };
        allow(&sub, 0o755);
        assert!(part_gone(&err), "{how}: {err}");
        // Still the disk's own kind and words.
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied, "{how}");
        assert_eq!(err.to_string(), "Permission denied (os error 13)", "{how}");
        // The one that could not go is there, whatever went before it.
        assert!(sub.join("b.md").exists(), "{how}");
    }
    let left: Vec<String> = ["a file", "a link", "a removal"].map(String::from).into();
    assert_eq!(names(t.path()), left, "nothing written aside stays");
}

/// Writing the file aside, or making the link aside, comes first, so a
/// folder is whole when that fails, here for a folder nothing can be made
/// in.
#[test]
fn a_failure_before_a_folder_begins_to_go_leaves_it_whole() {
    let t = tempfile::tempdir().unwrap();
    let a = Applier::new(t.path().to_path_buf());
    std::fs::create_dir(t.path().join("docs")).unwrap();
    std::fs::write(t.path().join("docs/a.md"), "a").unwrap();
    allow(t.path(), 0o555);
    let file = a.begin_file("docs").err().unwrap();
    let link = a.make_symlink("docs", "elsewhere").unwrap_err();
    allow(t.path(), 0o755);
    for err in [file, link] {
        assert!(!part_gone(&err), "{err}");
    }
    assert_eq!(std::fs::read(t.path().join("docs/a.md")).unwrap(), b"a");
    assert_eq!(names(t.path()), ["docs"]);
}

/// A file or link that can't be removed is one entry: there or not.
#[test]
fn a_file_that_could_not_be_removed_is_whole() {
    let t = tempfile::tempdir().unwrap();
    let a = Applier::new(t.path().to_path_buf());
    std::fs::create_dir(t.path().join("docs")).unwrap();
    std::fs::write(t.path().join("docs/a.md"), "a").unwrap();
    allow(&t.path().join("docs"), 0o555);
    let err = a.remove("docs/a.md", false).unwrap_err();
    allow(&t.path().join("docs"), 0o755);
    assert!(!part_gone(&err), "{err}");
    assert_eq!(std::fs::read(t.path().join("docs/a.md")).unwrap(), b"a");
}
