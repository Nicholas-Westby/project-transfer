//! What such a transfer tells of a step that nobody looks over: what went
//! for good, and what it brought back.

use super::tests::{failed, file, folder, pull, told, update};
use super::*;
use crate::manifest::Entry;
use std::collections::BTreeSet;

fn dir(rel: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::Dir,
    }
}

#[test]
fn what_both_had_and_goes_for_good_is_told_apart_from_what_one_had() {
    let changes = vec![
        update("edited.md"),
        Change::RemoveFile("gone.md".into()),
        Change::RemoveFile("theirs.md".into()),
        Change::RemoveDir {
            rel: "docs".into(),
            files: 2,
            ignored: 0,
        },
    ];
    let p = pull(vec![folder("app", changes, &[], &["theirs.md"])]);
    assert_eq!(told(&only_here(&p)), [("theirs.md", false, true)]);
    // A file that gets another text doesn't go.
    let both = both_had(&p);
    assert_eq!(
        told(&both),
        [("gone.md", false, true), ("docs", true, true)]
    );
}

#[test]
fn a_line_that_is_left_out_takes_nothing() {
    let changes = vec![Change::RemoveFile("gone.md".into())];
    let p = pull(vec![folder("app", changes, &["gone.md"], &[])]);
    assert!(both_had(&p).is_empty());
}

#[test]
fn what_comes_back_is_told_by_its_whole_folder() {
    let changes = vec![
        Change::Add(dir("docs")),
        Change::Add(file("docs/a.md")),
        Change::Add(file("docs/new.md")),
        Change::Add(file("docs/deep/b.md")),
        Change::Add(file("kept/c.md")),
        Change::Add(file("kept/d.md")),
        Change::Add(file("web/.git/HEAD")),
        Change::Add(file("web/.git/config")),
        Change::Add(file("new.md")),
    ];
    let mut f = folder("app", changes, &["kept/d.md"], &[]);
    f.brings_back = [
        "docs/a.md",
        "docs/deep/b.md",
        "kept/c.md",
        "kept/d.md",
        "web/.git/HEAD",
        "web/.git/config",
    ]
    .map(String::from)
    .into_iter()
    .collect::<BTreeSet<_>>()
    .into();
    let p = pull(vec![
        f,
        folder("other", vec![Change::Add(file("x"))], &[], &[]),
    ]);
    let back = |failures: &[crate::transfer::Failure]| -> Vec<String> {
        let all = brought_back(&p, &Failed::of(failures));
        all.into_iter()
            .map(|(folder, rel)| format!("{folder}: {rel}"))
            .collect()
    };
    // One that was unticked stays removed.
    let said = ["app: docs/", "app: kept/c.md", "app: web/.git/"];
    assert_eq!(back(&[]), said);
    assert_eq!(back(&[failed("app", "kept/c.md")]), [said[0], said[2]]);
}
