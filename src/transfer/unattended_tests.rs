use super::*;
use crate::manifest::{Entry, Kind, Plan};
use crate::model::Direction;
use crate::transfer::{Failure, FolderPreview};

pub(super) fn file(rel: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::File {
            size: 1,
            mtime_ms: 1,
            exec: false,
        },
    }
}

pub(super) fn update(rel: &str) -> Change {
    Change::Update {
        entry: file(rel),
        dest_newer: false,
    }
}

fn dir(rel: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::Dir,
    }
}

fn set(of: &[&str]) -> std::collections::BTreeSet<String> {
    of.iter().map(|s| s.to_string()).collect()
}

/// A folder as a preview shows it: the lines in `newer` start unticked,
/// and nothing shows the other computer ever had those in `unproven`.
pub(super) fn folder(
    name: &str,
    changes: Vec<Change>,
    newer: &[&str],
    unproven: &[&str],
) -> FolderPreview {
    FolderPreview {
        name: name.into(),
        plan: Plan {
            changes,
            needs_hash: Vec::new(),
        },
        unticked: set(newer),
        newer: set(newer),
        unproven: set(unproven).into(),
        ..Default::default()
    }
}

/// Each as its path, whether a folder was there and whether it was
/// removed.
pub(super) fn told(all: &[OnlyHere]) -> Vec<(&str, bool, bool)> {
    all.iter()
        .map(|w| (w.rel.as_str(), w.is_dir, w.removed))
        .collect()
}

/// Whether a file runs there is what was changed there: that stays unless all
/// of it is to go over.
#[test]
fn a_program_stays_one_unless_everything_goes() {
    let changes = ["run.sh", "build.sh", "plan.md"].map(update).to_vec();
    let mut f = folder("web", changes, &["run.sh", "plan.md"], &["plan.md"]);
    f.own_bit = set(&["run.sh", "build.sh", "plan.md"]).into();
    let went = |p: &Preview| -> Vec<String> {
        let chosen = p.folders[0].chosen();
        chosen.map(|c| c.rel().to_owned()).collect()
    };
    let mut p = pull(vec![f]);
    assert_eq!(
        told(&whole_but_programs(&mut p)),
        [("plan.md", false, false)]
    );
    assert_eq!(went(&p), ["build.sh", "plan.md"], "one has new text too");
    assert_eq!(p.folders[0].own_bit.len(), 3);
    whole(&mut p);
    assert_eq!(went(&p), ["run.sh", "build.sh", "plan.md"]);
    assert!(p.folders[0].own_bit.is_empty());
}

pub(super) fn failed(folder: &str, rel: &str) -> Failure {
    Failure {
        folder: folder.into(),
        rel: rel.into(),
        why: "Permission denied".into(),
        place: crate::net::Place::Here,
        part_gone: false,
    }
}

/// What a transfer in which `failures` failed took of `all`.
pub(super) fn took(all: &[OnlyHere], failures: &[Failure]) -> Vec<OnlyHere> {
    taken(all, &Failed::of(failures))
}

pub(super) fn pull(folders: Vec<FolderPreview>) -> Preview {
    Preview {
        request: TransferRequest {
            peer: uuid::Uuid::nil(),
            project: uuid::Uuid::nil(),
            direction: Direction::Pull,
            send_everything: false,
            only_chosen: false,
        },
        folders,
        left_out: Vec::new(),
        warnings: Vec::new(),
        link: None,
        description: false,
        description_left: false,
        sync: None,
        files_only: true,
        unseen: true,
        in_place: false,
    }
}

#[test]
fn every_line_is_ticked_and_what_only_this_computer_had_is_told() {
    let changes = vec![
        Change::Add(file("data/more.csv")),
        update("plan.txt"),
        update("notes.md"),
        update("same.md"),
        Change::RemoveFile("scratch.txt".into()),
        Change::RemoveDir {
            rel: "drafts".into(),
            files: 3,
            ignored: 1,
        },
        Change::RemoveFile("old.txt".into()),
        // A file here where the other computer has a folder, and a folder
        // here where it has a file.
        Change::Replace { entry: dir("kit") },
        Change::Replace {
            entry: file("docs"),
        },
        // On a disk with one name per spelling, written over `readme.md`.
        Change::Add(file("Readme.md")),
    ];
    // The preview unticks what is newer here. `notes.md` changed on both
    // computers, later on the other one: ticked, and this one's all the same.
    let newer = ["plan.txt", "scratch.txt", "drafts"];
    let unproven = [
        "plan.txt",
        "notes.md",
        "scratch.txt",
        "drafts",
        "kit",
        "docs",
        "Readme.md",
    ];
    let mut f = folder("garden", changes.clone(), &newer, &unproven);
    f.replaced = vec![crate::transfer::Replaced {
        rel: "docs".into(),
        files: 2,
        ignored: 0,
        by: "a file".into(),
        was_folder: true,
    }];
    let mut p = pull(vec![f]);
    // As a person finds it: what is newer here waits for a tick.
    assert_eq!(p.folders[0].chosen().count(), changes.len() - 3);

    let only_here = whole(&mut p);
    let chosen: Vec<&Change> = p.folders[0].chosen().collect();
    assert_eq!(chosen, changes.iter().collect::<Vec<_>>());
    assert_eq!(p.counts().unticked, 0);
    assert_eq!(p.counts(), p.counts_all_ticked());
    // Each is told by what was here and what became of it.
    let all = [
        ("plan.txt", false, false),
        ("notes.md", false, false),
        ("scratch.txt", false, true),
        ("drafts", true, true),
        ("kit", false, false),
        ("docs", true, false),
        ("Readme.md", false, false),
    ];
    assert_eq!(told(&only_here), all);
    assert!(only_here.iter().all(|w| w.folder == "garden"));
    // Each is taken by the line of its own path, and none in part.
    assert!(only_here.iter().all(|w| w.line == w.rel && !w.in_part));
    assert_eq!(took(&only_here, &[]), only_here);

    // A file that could not be written or removed is still as it was,
    // which a failure of the same name in another folder says nothing
    // about.
    let failures = [
        failed("garden", "plan.txt"),
        failed("garden", "scratch.txt"),
        failed("docs", "notes.md"),
    ];
    assert_eq!(
        told(&took(&only_here, &failures)),
        [
            ("notes.md", false, false),
            ("drafts", true, true),
            ("kit", false, false),
            ("docs", true, false),
            ("Readme.md", false, false),
        ]
    );
}

/// A commit changes a handful of files under `.git`, which mean nothing
/// one by one.
#[test]
fn a_repository_is_told_as_one_line() {
    let changes = vec![
        update(".git/index"),
        update(".git/refs/heads/main"),
        Change::RemoveDir {
            rel: ".git/objects/5a".into(),
            files: 1,
            ignored: 0,
        },
        update(".github/build.yml"),
        update("vendor/kit/.git/HEAD"),
    ];
    let unproven = [
        ".git/index",
        ".git/refs/heads/main",
        ".git/objects/5a",
        ".github/build.yml",
        "vendor/kit/.git/HEAD",
    ];
    let mut p = pull(vec![
        folder("garden", changes.clone(), &[], &unproven),
        folder("site", vec![update(".git/index")], &[], &[".git/index"]),
    ]);
    let lines = whole(&mut p);
    assert_eq!(lines.len(), 6);
    let said = took(&lines, &[]);
    let of: Vec<(&str, &str)> = said
        .iter()
        .map(|w| (w.folder.as_str(), w.rel.as_str()))
        .collect();
    assert_eq!(
        of,
        [
            ("garden", ".git"),
            ("garden", ".github/build.yml"),
            ("garden", "vendor/kit/.git"),
            ("site", ".git"),
        ]
    );
    assert_eq!(
        told(&said),
        [
            (".git", true, false),
            (".github/build.yml", false, false),
            ("vendor/kit/.git", true, false),
            (".git", true, false),
        ]
    );
    // One of its files that failed leaves the others taken.
    let some = [failed("garden", ".git/index")];
    assert_eq!(told(&took(&lines, &some))[0], (".git", true, false));
    // Also when what was taken of it first is a removal inside it: only
    // its own folder going is the repository's removal.
    let files = [
        failed("garden", ".git/index"),
        failed("garden", ".git/refs/heads/main"),
    ];
    assert_eq!(told(&took(&lines, &files))[0], (".git", true, false));
    // Only all of its lines failing leaves a repository as it was.
    let all_of_one = [failed("garden", "vendor/kit/.git/HEAD")];
    assert_eq!(
        told(&took(&lines, &all_of_one)),
        [
            (".git", true, false),
            (".github/build.yml", false, false),
            (".git", true, false),
        ]
    );

    // The other computer has no repository there: this one's goes whole.
    let gone = Change::RemoveDir {
        rel: ".git".into(),
        files: 20,
        ignored: 0,
    };
    let mut p = pull(vec![folder("garden", vec![gone], &[], &[".git"])]);
    let lines = whole(&mut p);
    assert_eq!(told(&took(&lines, &[])), [(".git", true, true)]);
}

#[test]
fn each_folder_is_whole_and_what_both_had_is_nothing_to_tell() {
    let mut p = pull(vec![
        folder("app", vec![update("a.rs")], &["a.rs"], &["a.rs"]),
        folder(
            "docs",
            vec![update("b.md"), Change::Add(file("c.md"))],
            &[],
            &[],
        ),
    ]);
    let only_here = whole(&mut p);
    assert_eq!(p.folders[0].chosen().count(), 1);
    assert_eq!(p.folders[1].chosen().count(), 2);
    let of: Vec<(&str, &str)> = only_here
        .iter()
        .map(|w| (w.folder.as_str(), w.rel.as_str()))
        .collect();
    assert_eq!(of, [("app", "a.rs")]);

    // A line the preview was given unticked for another reason is ticked
    // all the same, and is nothing to tell.
    let mut other = folder("app", vec![update("a.rs")], &[], &[]);
    other.unticked.insert("a.rs".into());
    let mut p = pull(vec![other]);
    assert!(whole(&mut p).is_empty());
    assert_eq!(p.folders[0].chosen().count(), 1);
}
