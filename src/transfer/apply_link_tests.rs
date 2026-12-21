//! A link to a folder where the mirror wants something else. On Windows
//! that link is a junction, which goes as a folder goes and not as a file.

use super::*;
use crate::transfer::unlink::tests::Linked;

#[test]
fn removing_a_link_to_a_folder_takes_the_link_and_leaves_the_folder() {
    for is_dir in [false, true] {
        let l = Linked::new("jlink");
        let a = Applier::new(l.root.clone());
        a.remove("jlink", is_dir).unwrap();
        assert!(l.names().is_empty());
    }
}

#[test]
fn a_folder_takes_the_place_of_a_link_to_one_and_leaves_no_temp_file() {
    let l = Linked::new("jlink");
    let a = Applier::new(l.root.clone());
    a.make_dir("jlink").unwrap();
    assert_eq!(l.names(), ["jlink"]);
    assert!(std::fs::symlink_metadata(&l.link).unwrap().is_dir());
    let held = std::fs::read_dir(&l.link).unwrap().count();
    assert_eq!(held, 0, "the new folder is not the one the link led to");
}

/// A rename does this by itself, on Windows too: here so that it stays so.
#[test]
fn a_file_takes_the_place_of_a_link_to_a_folder_and_leaves_no_temp_file() {
    let l = Linked::new("jlink");
    let a = Applier::new(l.root.clone());
    let mut p = a.begin_file("jlink").unwrap();
    p.write(b"now a file").unwrap();
    p.finish(1000, Some(false)).unwrap();
    assert_eq!(l.names(), ["jlink"]);
    assert!(std::fs::symlink_metadata(&l.link).unwrap().is_file());
    assert_eq!(std::fs::read(&l.link).unwrap(), b"now a file");
}
