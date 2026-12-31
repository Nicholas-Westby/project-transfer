use super::super::tests::{dir, file, held, man};
use super::super::unproven_tests::link;
use super::super::{Baseline, Read};
use super::*;
use crate::manifest::{Manifest, compare};
use crate::model::Os;

/// The lines of a pass from an empty copy into `dst`, where both held
/// `both` and had the folders `had`.
fn lines(dst: &Manifest, both: &Baseline, had: &[&str]) -> Vec<String> {
    let read = Read {
        dst,
        both: Some(both),
        own: None,
        usual: None,
        dest_os: Os::Windows,
    };
    let mut plan = compare(&man(vec![]), dst);
    apart(&mut plan, &read, |rel| had.contains(&rel));
    let said = plan.changes.iter().map(|c| match c {
        Change::RemoveDir { rel, files, .. } => format!("{rel}/ with {files}"),
        c => c.rel().to_owned(),
    });
    said.collect()
}

fn shed() -> Vec<Entry> {
    vec![
        dir("shed"),
        file("shed/a.md", 1, 100),
        dir("shed/old"),
        // Sorts between the folder and what is in it.
        file("shed/old.md", 1, 100),
        file("shed/old/b.md", 1, 100),
        file("shed/old/c.md", 1, 100),
    ]
}

fn files(all: &[Entry]) -> Vec<Entry> {
    let files = all.iter().filter(|e| e.kind != Kind::Dir);
    files.cloned().collect()
}

#[test]
fn a_folder_that_both_held_goes_as_one() {
    let all = shed();
    let both = held(&files(&all));
    assert_eq!(lines(&man(all), &both, &[]), ["shed/ with 4"]);
}

#[test]
fn what_the_other_computer_has_of_its_own_in_it_stays_and_the_rest_goes() {
    let mut all = shed();
    let both = held(&files(&all));
    all.push(file("shed/mine.md", 5, 900));
    let rest = ["shed/a.md", "shed/old/ with 2", "shed/old.md"];
    assert_eq!(lines(&man(all.clone()), &both, &[]), rest);
    // One that it changed is its own too, and so are files that are ignored.
    all[5] = file("shed/old/c.md", 2, 900);
    let rest = ["shed/a.md", "shed/old.md", "shed/old/b.md"];
    assert_eq!(lines(&man(all), &both, &[]), rest);
    let mut dst = man(shed());
    for folder in ["shed", "shed/old"] {
        dst.ignored_in_dir.insert(folder.into(), 3);
    }
    let rest = ["shed/a.md", "shed/old.md", "shed/old/b.md", "shed/old/c.md"];
    assert_eq!(lines(&dst, &both, &[]), rest);
}

/// Nothing on record says who made it.
#[test]
fn a_link_that_nothing_tells_of_stays() {
    let mut all = shed();
    let both = held(&files(&all));
    all.push(link("shed/there", "../elsewhere"));
    let rest = ["shed/a.md", "shed/old/ with 2", "shed/old.md"];
    assert_eq!(lines(&man(all), &both, &[]), rest);
}

/// Half of one is broken.
#[test]
fn a_repository_goes_whole_or_stays() {
    let mut all = vec![
        dir("shed"),
        dir("shed/.git"),
        file("shed/.git/HEAD", 1, 100),
        dir("shed/.git/refs"),
        file("shed/.git/refs/main", 1, 100),
        file("shed/a.md", 1, 100),
    ];
    let both = held(&files(&all));
    assert_eq!(lines(&man(all.clone()), &both, &[]), ["shed/ with 3"]);
    // It has something else of its own.
    all.push(file("shed/mine.md", 1, 900));
    let whole = ["shed/.git/ with 2", "shed/a.md"];
    assert_eq!(lines(&man(all.clone()), &both, &[]), whole);
    // It has a commit of its own.
    all[2] = file("shed/.git/HEAD", 1, 900);
    assert_eq!(lines(&man(all), &both, &[]), ["shed/a.md"]);
}

/// Someone who makes a folder is about to put something there.
#[test]
fn an_empty_folder_goes_only_where_both_had_it() {
    let both = held(&[file("shed/a.md", 1, 100)]);
    let dst = man(vec![dir("made"), dir("made/in it"), dir("left")]);
    assert_eq!(lines(&dst, &both, &["left"]), ["left/ with 0"]);
    // In one that goes by its files nobody misses it.
    let dst = man(vec![
        dir("shed"),
        file("shed/a.md", 1, 100),
        dir("shed/new"),
    ]);
    assert_eq!(lines(&dst, &both, &[]), ["shed/ with 1"]);
    // And beside something of its own.
    let own = file("shed/mine.md", 1, 900);
    let dst = man(vec![dir("shed"), own, dir("shed/new"), dir("shed/old")]);
    assert_eq!(lines(&dst, &both, &["shed/old"]), ["shed/old/ with 0"]);
}
