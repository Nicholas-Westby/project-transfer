//! `find`'s `brings_back`: files a transfer adds where they were removed,
//! which is something their computer's user did.

use super::tests::{dir, file, held, man};
use super::unproven_tests::{all, found, link};
use crate::transfer::baseline::link_fingerprint;

#[test]
fn a_file_that_both_held_and_only_one_still_has_was_removed_there() {
    let was = held(&[file("gone.md", 1, 100), file("edited.md", 1, 100)]);
    let src = man(vec![
        file("gone.md", 1, 100),
        // Changed here since it was removed there: a new one to either.
        file("edited.md", 2, 500),
        file("new.md", 1, 100),
    ]);
    let none = man(Vec::new());
    assert_eq!(
        all(&found(&src, &none, Some(&was), None).brings_back),
        ["gone.md"]
    );
    // An older record shows as well that it was there.
    assert_eq!(
        all(&found(&src, &none, None, Some(&was)).brings_back),
        ["gone.md"]
    );
    assert!(found(&src, &none, None, None).brings_back.is_empty());
    // One that is still there is no matter of this.
    let dst = man(vec![file("gone.md", 3, 900)]);
    assert!(found(&src, &dst, Some(&was), None).brings_back.is_empty());
}

#[test]
fn a_folder_comes_back_with_what_was_in_it_and_a_link_as_a_file_does() {
    let mut was = held(&[file("docs/a.md", 1, 100)]);
    was.add([link_fingerprint("now", "a.md")].into_iter().collect());
    let src = man(vec![
        dir("docs"),
        file("docs/a.md", 1, 100),
        // No record holds a folder, so nothing tells whether it is new.
        dir("empty"),
        link("now", "a.md"),
        link("other", "a.md"),
    ]);
    let back = found(&src, &man(Vec::new()), Some(&was), None).brings_back;
    assert_eq!(all(&back), ["docs/a.md", "now"]);
}
