//! A disk that ignores case folds letters by a table of its own, which is
//! not `to_lowercase`: the two sigmas are one name on a Mac. A transfer
//! writes the one and then says that the other goes. What tells them to be
//! one file is the disk, by what it calls the file.

use super::tests::names;
use super::*;

/// Final and medial sigma, which `to_lowercase` keeps apart.
const SIGMAS: (&str, &str) = ("\u{3c2}", "\u{3c3}");

/// Whether this disk holds `a` and `b` as one name; where it doesn't, the
/// test has nothing to show, and says so in its output.
fn one_name(dir: &Path, a: &str, b: &str) -> bool {
    std::fs::write(dir.join(a), "").unwrap();
    let one = dir.join(b).exists();
    std::fs::remove_file(dir.join(a)).unwrap();
    if !one {
        eprintln!("this disk tells {a:?} and {b:?} apart, so there is nothing to show");
    }
    one
}

#[test]
fn removing_a_name_the_disk_folds_onto_a_file_just_written_keeps_it() {
    let t = tempfile::tempdir().unwrap();
    let (old, new) = (format!("{}.txt", SIGMAS.0), format!("{}.txt", SIGMAS.1));
    assert_ne!(old.to_lowercase(), new.to_lowercase());
    if !one_name(t.path(), &old, &new) {
        return;
    }
    let a = Applier::new(t.path().to_path_buf());
    std::fs::write(t.path().join(&old), "old").unwrap();
    let mut p = a.begin_file(&new).unwrap();
    p.write(b"new").unwrap();
    p.finish(0, Some(false)).unwrap();
    a.remove(&old, false).unwrap();
    let kept = std::fs::read_to_string(t.path().join(&new));
    assert_eq!(kept.unwrap(), "new");
    // Under the old one, every check would list the two as changes.
    assert_eq!(names(t.path()), [new]);
}

#[test]
fn removing_a_name_the_disk_folds_onto_a_folder_just_made_keeps_its_files() {
    let t = tempfile::tempdir().unwrap();
    if !one_name(t.path(), SIGMAS.0, SIGMAS.1) {
        return;
    }
    let a = Applier::new(t.path().to_path_buf());
    std::fs::create_dir(t.path().join(SIGMAS.0)).unwrap();
    a.make_dir(SIGMAS.1).unwrap();
    let mut p = a.begin_file(&format!("{}/menu.md", SIGMAS.1)).unwrap();
    p.write(b"soup").unwrap();
    p.finish(0, Some(false)).unwrap();
    a.remove(SIGMAS.0, true).unwrap();
    let kept = std::fs::read_to_string(t.path().join(SIGMAS.1).join("menu.md"));
    assert_eq!(kept.unwrap(), "soup");
    assert_eq!(names(t.path()), [SIGMAS.1]);
}

/// Case alone is a fold every such disk knows, and one the preview keeps
/// out of its plans; this is what holds if a plan has it all the same.
#[test]
fn removing_another_case_of_a_file_just_written_keeps_it() {
    let t = tempfile::tempdir().unwrap();
    if !one_name(t.path(), "readme.md", "README.md") {
        return;
    }
    let a = Applier::new(t.path().to_path_buf());
    std::fs::write(t.path().join("readme.md"), "old").unwrap();
    let mut p = a.begin_file("README.md").unwrap();
    p.write(b"new").unwrap();
    p.finish(0, Some(false)).unwrap();
    a.remove("readme.md", false).unwrap();
    let kept = std::fs::read_to_string(t.path().join("README.md"));
    assert_eq!(kept.unwrap(), "new");
}

/// A computer that isn't a Mac is told a name composed, however it is stored
/// here, and says by that one that it goes.
#[test]
fn a_name_stored_with_its_accents_apart_takes_other_letters_too() {
    let t = tempfile::tempdir().unwrap();
    let (stored, told, new) = ("Gro\u{308}ße.md", "Gr\u{f6}ße.md", "Gr\u{f6}sse.md");
    if !one_name(t.path(), stored, new) {
        return;
    }
    let a = Applier::new(t.path().to_path_buf());
    std::fs::write(t.path().join(stored), "old").unwrap();
    let mut p = a.begin_file(new).unwrap();
    p.write(b"new").unwrap();
    p.finish(0, Some(false)).unwrap();
    a.remove(told, false).unwrap();
    assert_eq!(names(t.path()), [new]);
    let kept = std::fs::read_to_string(t.path().join(new));
    assert_eq!(kept.unwrap(), "new");
}
