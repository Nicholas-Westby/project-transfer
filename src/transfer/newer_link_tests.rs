//! What `find` makes of links, which a record holds by path and target.

use super::tests::{dir, file, held, man, unproven};
use super::unproven_tests::{all, found, link};
use super::*;
use crate::transfer::baseline::{fingerprint, link_fingerprint};

#[test]
fn a_link_the_last_transfer_left_is_proven() {
    let (src, dst) = (
        man(vec![link("current", "v2")]),
        man(vec![link("current", "v1")]),
    );
    let both: Baseline = [link_fingerprint("current", "v1")].into_iter().collect();
    assert!(unproven(&src, &dst, Some(&both)).is_empty());
    assert!(unproven(&man(vec![]), &dst, Some(&both)).is_empty());
    // Pointed elsewhere here since, or made here: nothing shows that the
    // other computer ever had it.
    let mine = man(vec![link("current", "mine")]);
    assert_eq!(unproven(&src, &mine, Some(&both)), ["current"]);
    assert_eq!(unproven(&man(vec![]), &mine, Some(&both)), ["current"]);
    // A file of that path and a link are never the same on record.
    let as_file = held(&[file("current", 2, 0)]);
    assert_eq!(unproven(&src, &dst, Some(&as_file)), ["current"]);
}

/// A record from before links were kept holds none. Read as "changed
/// since", that would untick every line that takes a link.
#[test]
fn a_record_says_a_link_was_held_or_nothing_so_no_tick_moves() {
    let files = [
        file("a.md", 1, 100),
        file("old/a.md", 1, 100),
        file("was-file", 1, 100),
    ];
    let links = [
        ("current", "v1"),
        ("gone", "v1"),
        ("now-file", "a.md"),
        ("old/latest", "a.md"),
    ];
    let src = man(vec![
        file("a.md", 2, 200),
        link("current", "v2"),
        file("now-file", 1, 100),
        link("was-file", "a.md"),
    ]);
    let mut here = vec![
        file("a.md", 1, 100),
        dir("old"),
        file("old/a.md", 1, 100),
        file("was-file", 1, 100),
    ];
    here.extend(links.iter().map(|(rel, target)| link(rel, target)));
    let dst = man(here);
    let without_links = held(&files);
    let fingerprints = links.iter().map(|(rel, to)| link_fingerprint(rel, to));
    let with_links: Baseline = fingerprints
        .chain(files.iter().map(|f| match f.kind {
            Kind::File { size, mtime_ms, .. } => fingerprint(&f.rel, size, mtime_ms),
            _ => unreachable!(),
        }))
        .collect();
    let old = found(&src, &dst, Some(&without_links), None);
    let new = found(&src, &dst, Some(&with_links), None);
    assert_eq!(all(&old.unproven), ["current", "gone", "now-file", "old"]);
    assert!(new.unproven.is_empty(), "{:?}", new.unproven);
    assert!(old.newer.is_empty() && new.newer.is_empty());
    // A link pointed elsewhere here since is unproven, and unticked no
    // more than it was: the record can't tell it from one it never held.
    let mut changed = dst.clone();
    for e in &mut changed.entries {
        if let Kind::Symlink { target } = &mut e.kind {
            *target = "mine".into();
        }
    }
    let new = found(&src, &changed, Some(&with_links), None);
    assert_eq!(all(&new.unproven), ["current", "gone", "now-file", "old"]);
    assert!(new.newer.is_empty(), "{:?}", new.newer);
}
