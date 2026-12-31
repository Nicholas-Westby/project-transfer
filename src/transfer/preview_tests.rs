use super::*;
use crate::manifest::{Entry, Kind, Manifest, compare};
use crate::transfer::replaced_folders;

fn f(rel: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::File {
            size: 1,
            mtime_ms: 1,
            exec: false,
        },
    }
}

fn d(rel: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::Dir,
    }
}

fn link(rel: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::Symlink { target: "x".into() },
    }
}

fn man(mut entries: Vec<Entry>, ignored: &[(&str, u64)]) -> Manifest {
    entries.sort_by(|a, b| a.rel.cmp(&b.rel));
    Manifest {
        entries,
        ignored_in_dir: ignored.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        ..Default::default()
    }
}

pub(in crate::transfer) fn preview(plans: Vec<Plan>) -> Preview {
    Preview {
        request: TransferRequest {
            peer: uuid::Uuid::nil(),
            project: uuid::Uuid::nil(),
            direction: Direction::Push,
            send_everything: false,
            only_chosen: false,
        },
        folders: plans
            .into_iter()
            .map(|plan| FolderPreview {
                folder: uuid::Uuid::nil(),
                name: "f".into(),
                source_path: "/a".into(),
                dest_path: "/b".into(),
                dest_will_be_created: false,
                plan,
                skipped: vec![],
                left_in_place: vec![],
                replaced: vec![],
                leftovers: vec![],
                baseline: Default::default(),
                ..Default::default()
            })
            .collect(),
        left_out: Vec::new(),
        warnings: vec![],
        link: None,
        description: false,
        description_left: false,
        sync: None,
        files_only: false,
        unseen: false,
        in_place: false,
    }
}

#[test]
fn counts_add_up_across_folders() {
    let p1 = Plan {
        changes: vec![
            Change::Add(f("a")),
            Change::Add(d("dir")),
            Change::Update {
                entry: f("u"),
                dest_newer: true,
            },
            Change::Replace { entry: f("r") },
            Change::TimestampOnly(f("t")),
        ],
        needs_hash: vec![],
    };
    let p2 = Plan {
        changes: vec![
            Change::RemoveFile("x".into()),
            Change::RemoveDir {
                rel: "old".into(),
                files: 3,
                ignored: 4,
            },
        ],
        needs_hash: vec![],
    };
    let p = preview(vec![p1, p2]);
    assert_eq!(
        p.counts(),
        Counts {
            added: 1,
            changed: 2,
            timestamp_only: 1,
            removed_files: 8,
            dest_newer: 0,
            unticked: 0,
            folders: 1,
        }
    );
    assert!(!p.is_empty());
    assert!(preview(vec![Plan::default()]).is_empty());
    // Removing an empty folder is still a change.
    let empty_dir = Plan {
        changes: vec![Change::RemoveDir {
            rel: "e".into(),
            files: 0,
            ignored: 0,
        }],
        needs_hash: vec![],
    };
    assert!(!preview(vec![empty_dir]).is_empty());
}

#[test]
fn replacing_a_folder_counts_every_file_inside_it() {
    let src = man(vec![f("x"), d("y"), f("z"), link("w")], &[]);
    let dst = man(
        vec![
            d("x"),
            f("x/a"),
            f("y"),
            d("z"),
            d("w"),
            d("w/s"),
            f("w/s/1"),
            f("w/2"),
        ],
        &[("", 5), ("x", 5)],
    );
    let plan = compare(&src, &dst);
    let r = replaced_folders(&plan, &dst);
    assert_eq!(
        r,
        vec![
            Replaced {
                rel: "w".into(),
                files: 2,
                ignored: 0,
                by: "a link".into(),
                was_folder: true,
            },
            Replaced {
                rel: "x".into(),
                files: 6,
                ignored: 5,
                by: "a file".into(),
                was_folder: true,
            },
        ]
    );
    assert_eq!(
        r[0].warning(),
        "Replacing folder `w` with a link removes 2 files inside it."
    );
    assert_eq!(
        r[1].warning(),
        "Replacing folder `x` with a file removes 6 files inside it (5 of them ignored)."
    );
    let one = Replaced {
        rel: "q".into(),
        files: 1,
        ignored: 0,
        by: "a file".into(),
        was_folder: true,
    };
    assert_eq!(
        one.warning(),
        "Replacing folder `q` with a file removes 1 file inside it."
    );

    let mut p = preview(vec![plan]);
    p.folders[0].replaced = r;
    assert_eq!(p.counts().removed_files, 8);
}

#[test]
fn an_unticked_line_counts_everything_inside_it() {
    let plan = Plan {
        changes: vec![
            Change::Add(d("dir")),
            Change::Add(f("dir/a")),
            Change::Add(f("dir2")),
            Change::Update {
                entry: f("u"),
                dest_newer: true,
            },
            Change::Update {
                entry: f("v"),
                dest_newer: false,
            },
            Change::Replace { entry: f("x") },
            Change::RemoveDir {
                rel: "old".into(),
                files: 3,
                ignored: 4,
            },
        ],
        needs_hash: vec![],
    };
    let mut p = preview(vec![plan]);
    let fp = &mut p.folders[0];
    fp.replaced = vec![Replaced {
        rel: "x".into(),
        files: 2,
        ignored: 0,
        by: "a file".into(),
        was_folder: true,
    }];
    fp.newer = ["u".to_string(), "v".to_string()].into();
    // A folder takes what is inside along, but not a name that only starts
    // like it; replacing x goes with the folder it replaces.
    fp.unticked = ["dir", "u", "x", "old"].map(String::from).into();
    assert_eq!(
        p.counts(),
        Counts {
            added: 1,
            changed: 1,
            timestamp_only: 0,
            removed_files: 0,
            dest_newer: 1,
            unticked: 1 + 1 + 1 + 7 + 2,
            folders: 0,
        }
    );
    assert!(p.does_something() && !p.all_unticked());
    let fp = &mut p.folders[0];
    fp.unticked.extend(["dir2", "v"].map(String::from));
    assert!(p.all_unticked() && !p.does_something());
    p.description = true;
    assert!(p.does_something(), "the description still goes");
}

#[test]
fn a_replaced_entry_follows_the_change_that_writes_over_it() {
    let plan = Plan {
        changes: vec![Change::Add(f("readme.md")), Change::Add(f("Readme.MD"))],
        needs_hash: vec![],
    };
    let mut p = preview(vec![plan]);
    let r = Replaced {
        rel: "README.md".into(),
        files: 3,
        ignored: 0,
        by: "a file".into(),
        was_folder: true,
    };
    // On a disk that ignores case, the first path differing only by case.
    assert_eq!(p.folders[0].writer_of(&r), Some("readme.md"));
    p.folders[0].replaced = vec![r];
    p.folders[0].unticked.insert("readme.md".into());
    assert_eq!((p.counts().removed_files, p.counts().unticked), (0, 4));
}

#[test]
fn a_replaced_entry_follows_another_spelling_of_its_name_too() {
    let adds = ["Strasse", "Caf\u{e9}/a.md"].map(|rel| Change::Add(f(rel)));
    let plan = Plan {
        changes: adds.into(),
        needs_hash: vec![],
    };
    let mut p = preview(vec![plan]);
    let was = |rel: &str| Replaced {
        rel: rel.into(),
        files: 3,
        ignored: 0,
        by: "a file".into(),
        was_folder: true,
    };
    let fp = &mut p.folders[0];
    assert_eq!(fp.writer_of(&was("Straße")), Some("Strasse"));
    assert_eq!(
        fp.writer_of(&was("Cafe\u{301}/a.md")),
        Some("Caf\u{e9}/a.md")
    );
    assert_eq!(fp.writer_of(&was("Stras")), None);
    fp.replaced = vec![was("Straße")];
    fp.unticked.insert("Strasse".into());
    assert!(fp.keeps(&fp.replaced[0]), "nothing takes its place");
}
