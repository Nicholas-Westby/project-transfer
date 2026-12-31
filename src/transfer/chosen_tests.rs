use super::*;
use crate::manifest::{Entry, Kind, Plan};

fn file(rel: &str) -> Entry {
    let kind = Kind::File {
        size: 1,
        mtime_ms: 0,
        exec: false,
    };
    Entry {
        rel: rel.into(),
        kind,
    }
}

fn dir(rel: &str) -> Change {
    Change::Add(Entry {
        rel: rel.into(),
        kind: Kind::Dir,
    })
}

/// A new folder with two files, one of them deeper, a changed file, a
/// commit and a file that only the receiving computer has.
fn folder() -> FolderPreview {
    let changes = vec![
        dir("new"),
        Change::Add(file("new/a.txt")),
        dir("new/deep"),
        Change::Add(file("new/deep/b.txt")),
        Change::Update {
            entry: file("notes.md"),
            dest_newer: false,
        },
        Change::Update {
            entry: file(".git/HEAD"),
            dest_newer: false,
        },
        Change::Add(file(".git/objects/1")),
        Change::RemoveFile("theirs.md".into()),
    ];
    FolderPreview {
        name: "app".into(),
        plan: Plan {
            changes,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn goes(f: &FolderPreview) -> Vec<&str> {
    f.chosen().map(Change::rel).collect()
}

#[test]
fn a_file_ticked_alone_brings_only_the_folders_it_is_in() {
    let mut f = folder();
    f.untick_all();
    assert!(goes(&f).is_empty());
    f.tick("new/deep/b.txt");
    assert_eq!(goes(&f), ["new", "new/deep", "new/deep/b.txt"]);
    // As it is unticked again, its folders stay ticked: they are lines of
    // their own.
    f.untick("new/deep/b.txt");
    assert_eq!(goes(&f), ["new", "new/deep"]);
}

#[test]
fn a_file_ticked_under_an_unticked_folder_leaves_the_rest_of_it_out() {
    let mut f = folder();
    f.untick("new");
    f.tick("new/a.txt");
    let all = goes(&f);
    assert!(all.contains(&"new/a.txt") && !all.contains(&"new/deep"));
    assert!(!all.contains(&"new/deep/b.txt"));
}

#[test]
fn a_ticked_folder_brings_all_that_is_in_it() {
    let mut f = folder();
    f.untick_all();
    f.tick("new");
    let want = ["new", "new/a.txt", "new/deep", "new/deep/b.txt"];
    assert_eq!(goes(&f), want);
}

#[test]
fn a_repository_goes_or_stays_as_one() {
    let mut f = folder();
    f.untick_all();
    assert!(f.unticked.contains(".git") && !f.unticked.contains(".git/HEAD"));
    f.tick(".git");
    assert_eq!(goes(&f), [".git/HEAD", ".git/objects/1"]);
}

#[test]
fn a_folder_in_a_files_place_goes_out_with_the_last_file_in_it() {
    let place = Entry {
        rel: "x".into(),
        kind: Kind::Dir,
    };
    let mut f = folder();
    f.plan.changes = vec![
        Change::Replace { entry: place },
        dir("x/deep"),
        Change::Add(file("x/deep/a")),
        Change::Add(file("x/b")),
    ];
    f.untick_all();
    f.tick("x/deep/a");
    f.tick("x/b");
    f.untick("x/b");
    assert_eq!(goes(&f), ["x", "x/deep", "x/deep/a"]);
    f.untick("x/deep/a");
    assert!(goes(&f).is_empty(), "{:?}", goes(&f));

    // No program's paths take that file away either.
    let mut p = preview(vec![f]);
    let why = choose(&mut p, &asked(None, &["x/b"])).unwrap_err();
    assert!(why.0.starts_with("`x` is of one kind"), "{why}");
}

fn preview(folders: Vec<FolderPreview>) -> Preview {
    let mut p = crate::transfer::preview::tests::preview(Vec::new());
    p.folders = folders;
    p
}

fn asked(folder: Option<&str>, paths: &[&str]) -> Paths {
    Paths {
        folder: folder.map(String::from),
        paths: paths.iter().map(|p| p.to_string()).collect(),
    }
}

#[test]
fn a_programs_paths_go_alone_and_never_remove() {
    let mut p = preview(vec![folder()]);
    let paths = asked(None, &["new/deep", "notes.md", "theirs.md", "same.md"]);
    let idle = choose(&mut p, &paths).unwrap();
    assert_eq!(idle, ["same.md", "theirs.md"]);
    let want = ["new", "new/deep", "new/deep/b.txt", "notes.md"];
    assert_eq!(goes(&p.folders[0]), want);
}

#[test]
fn a_project_of_several_folders_needs_the_folder_named() {
    let mut other = folder();
    other.name = "docs".into();
    let mut p = preview(vec![folder(), other]);
    let why = choose(&mut p, &asked(None, &["notes.md"])).unwrap_err();
    assert!(why.0.contains("`app`, `docs`"), "{why}");
    assert!(choose(&mut p, &asked(Some("web"), &["notes.md"])).is_err());
    choose(&mut p, &asked(Some("docs"), &["notes.md"])).unwrap();
    assert!(goes(&p.folders[0]).is_empty());
    assert_eq!(goes(&p.folders[1]), ["notes.md"]);
}

/// So a program can hand on what it read in a compare as it is.
#[test]
fn a_path_can_begin_with_its_folders_name_as_a_compare_lists_it() {
    let mut p = preview(vec![folder()]);
    let paths = asked(None, &["app/notes.md", "new/a.txt", "app/same.md"]);
    let idle = choose(&mut p, &paths).unwrap();
    // Told as it was given.
    assert_eq!(idle, ["app/same.md"]);
    assert_eq!(goes(&p.folders[0]), ["new", "new/a.txt", "notes.md"]);

    // What really is in a folder of the same name goes first.
    let mut f = folder();
    f.plan.changes.push(Change::Add(file("app/notes.md")));
    let mut p = preview(vec![f]);
    choose(&mut p, &asked(None, &["app/notes.md"])).unwrap();
    assert_eq!(goes(&p.folders[0]), ["app/notes.md"]);

    // Of several folders each path says its own.
    let mut docs = folder();
    docs.name = "docs".into();
    let mut p = preview(vec![folder(), docs]);
    let paths = asked(None, &["docs/notes.md", "app/new/a.txt", "docs/same.md"]);
    assert_eq!(choose(&mut p, &paths).unwrap(), ["docs/same.md"]);
    assert_eq!(goes(&p.folders[0]), ["new", "new/a.txt"]);
    assert_eq!(goes(&p.folders[1]), ["notes.md"]);
    let odd = asked(None, &["docs/notes.md", "docsy/notes.md"]);
    assert!(choose(&mut p, &odd).is_err());
}

/// The answer names it under what is skipped, with why.
#[test]
fn a_skipped_path_is_not_one_that_is_the_same_on_both() {
    let mut f = folder();
    let skipped = ["CON.txt", "logs/aux"].map(|rel| (rel.to_string(), "why".to_string()));
    f.skipped = skipped.to_vec();
    let mut p = preview(vec![f]);
    let idle = choose(&mut p, &asked(None, &["CON.txt", "logs", "same.md"])).unwrap();
    assert_eq!(idle, ["same.md"]);
}
