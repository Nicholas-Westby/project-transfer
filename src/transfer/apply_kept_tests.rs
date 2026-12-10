//! What is at a path stays until what takes its place can be there. A
//! change that fails before that leaves the path as it was, which is what
//! a transfer says of every line that failed.

use super::tests::names;
use super::*;

/// The folder is made once the file is out of its way, and the file comes
/// back when that fails: a full disk, say, which no test can arrange.
#[test]
fn a_file_stays_when_the_folder_of_its_name_cannot_be_made() {
    let t = tempfile::tempdir().unwrap();
    let a = Applier::new(t.path().to_path_buf());
    std::fs::write(t.path().join("notes"), "made here").unwrap();
    let err = a
        .make_dir_by("notes", |_| Err(io::Error::other("no room")))
        .unwrap_err();
    assert_eq!(err.to_string(), "no room");
    assert_eq!(std::fs::read(t.path().join("notes")).unwrap(), b"made here");
    assert_eq!(names(t.path()), ["notes"], "nothing is left aside");

    a.make_dir("notes").unwrap();
    assert!(t.path().join("notes").is_dir());
    assert_eq!(names(t.path()), ["notes"], "nothing is left aside");
}

/// A link is made aside before the folder of its name goes, so one that
/// can't be made costs nothing: here its target is no path at all.
#[cfg(unix)]
#[test]
fn a_folder_stays_when_the_link_of_its_name_cannot_be_made() {
    let t = tempfile::tempdir().unwrap();
    let a = Applier::new(t.path().to_path_buf());
    std::fs::create_dir(t.path().join("docs")).unwrap();
    std::fs::write(t.path().join("docs/a.md"), "made here").unwrap();
    let err = a.make_symlink("docs", "no\0path").unwrap_err();
    assert!(!super::super::part_gone::part_gone(&err), "{err}");
    assert_eq!(
        std::fs::read(t.path().join("docs/a.md")).unwrap(),
        b"made here"
    );
    assert_eq!(names(t.path()), ["docs"], "nothing is left aside");

    a.make_symlink("docs", "elsewhere").unwrap();
    let link = std::fs::read_link(t.path().join("docs")).unwrap();
    assert_eq!(link, Path::new("elsewhere"));
    assert_eq!(names(t.path()), ["docs"], "nothing is left aside");
}
