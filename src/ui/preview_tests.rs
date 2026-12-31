use super::*;
use crate::manifest::{Entry, Kind, Plan};
use crate::transfer::{FolderPreview, TransferRequest};

pub(super) fn file(rel: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::File {
            size: 1,
            mtime_ms: 0,
            exec: false,
        },
    }
}

pub(super) fn preview(direction: Direction, changes: Vec<Change>) -> Preview {
    Preview {
        request: TransferRequest {
            peer: uuid::Uuid::nil(),
            project: uuid::Uuid::nil(),
            direction,
            send_everything: false,
            only_chosen: false,
        },
        folders: vec![FolderPreview {
            folder: uuid::Uuid::nil(),
            name: "app".into(),
            source_path: "/a".into(),
            dest_path: "/b".into(),
            dest_will_be_created: false,
            plan: Plan {
                changes,
                needs_hash: vec![],
            },
            skipped: vec![("aux.txt".into(), "`aux.txt` is reserved on Windows.".into())],
            left_in_place: vec![],
            replaced: vec![],
            leftovers: vec![],
            baseline: Default::default(),
            ..Default::default()
        }],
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

/// `preview` with `newer` newer on the receiving computer.
fn with_newer(direction: Direction, changes: Vec<Change>, newer: &[&str]) -> Preview {
    let mut p = preview(direction, changes);
    p.folders[0].newer = newer.iter().map(|r| r.to_string()).collect();
    p
}

#[test]
fn a_pull_says_the_newer_file_is_on_this_computer() {
    let changes = vec![Change::Update {
        entry: file("README.md"),
        dest_newer: false,
    }];
    let p = with_newer(Direction::Pull, changes.clone(), &["README.md"]);
    assert_eq!(
        group(&p, "Desk").changed[0].text,
        "README.md (newer on this computer)"
    );
    let p = with_newer(Direction::Push, changes, &["README.md"]);
    assert_eq!(
        group(&p, "Desk").changed[0].text,
        "README.md (newer on Desk)"
    );
}

#[test]
fn a_line_under_an_unticked_folder_is_unticked_with_it() {
    let changes = vec![
        Change::Add(Entry {
            rel: "src".into(),
            kind: Kind::Dir,
        }),
        Change::Add(file("src/a.rs")),
        Change::Add(file("src2.rs")),
    ];
    let mut p = preview(Direction::Push, changes);
    p.folders[0].unticked.insert("src".into());
    let ticks: Vec<_> = group(&p, "Desk").added.iter().map(|l| l.tick).collect();
    assert_eq!(ticks, [Tick::Off, Tick::Under, Tick::On]);
}

#[test]
fn a_replaced_entry_s_box_is_the_box_of_what_replaces_it() {
    let mut p = preview(Direction::Push, vec![Change::Replace { entry: file("x") }]);
    p.folders[0].replaced = vec![crate::transfer::Replaced {
        rel: "x".into(),
        files: 2,
        ignored: 0,
        by: "a file".into(),
        was_folder: true,
    }];
    p.folders[0].unticked.insert("x".into());
    let g = group(&p, "Desk");
    let r = &g.removed[0];
    assert_eq!((r.tick_rel.as_deref(), r.tick), (Some("x"), Tick::Off));
    // Nothing replaces it, so nothing warns about it.
    assert_eq!(warnings(&p, "Desk").len(), 1, "{:?}", warnings(&p, "Desk"));
}

#[test]
fn newer_lines_say_whether_they_are_unticked_or_will_be_lost() {
    let changes = vec![
        Change::Update {
            entry: file("a.md"),
            dest_newer: true,
        },
        Change::Update {
            entry: file("b.md"),
            dest_newer: true,
        },
        Change::RemoveDir {
            rel: "notes".into(),
            files: 2,
            ignored: 0,
        },
    ];
    let mut p = with_newer(Direction::Push, changes, &["a.md", "b.md", "notes"]);
    p.folders[0].unticked = p.folders[0].newer.clone();
    assert_eq!(
        warnings(&p, "Desk")[0],
        "2 files and 1 folder newer on Desk are unticked, so they stay as they are. Tick them \
         to include them anyway."
    );
    let mut few = p.clone();
    few.request.only_chosen = true;
    let said = warnings(&few, "Desk");
    assert!(!said.iter().any(|w| w.contains("unticked")), "{said:?}");
    assert_eq!(
        group(&p, "Desk").removed[0].text,
        "Remove folder notes (2 files, some newer on Desk)"
    );
    p.folders[0].unticked.remove("a.md");
    p.folders[0].unticked.remove("notes");
    let w = warnings(&p, "Desk");
    assert_eq!(
        w[..2],
        [
            "1 file and 1 folder newer on Desk will be replaced or removed. Check before you \
             continue.",
            "1 file newer on Desk is unticked, so it stays as it is. Tick it to include it \
             anyway.",
        ]
    );
}

#[test]
fn lines_name_their_folder_and_leave_its_name_out() {
    let mut p = preview(Direction::Push, vec![Change::Add(file("src/new.rs"))]);
    let mut second = p.folders[0].clone();
    second.name = "plant-data".into();
    second.plan.changes = vec![
        Change::Add(file("beds/north.csv")),
        Change::Add(file(".git/HEAD")),
        Change::RemoveDir {
            rel: "old".into(),
            files: 2,
            ignored: 0,
        },
    ];
    p.folders.push(second);
    let g = group(&p, "Desk");
    let added: Vec<_> = g
        .added
        .iter()
        .map(|l| (l.folder, l.rel.as_str(), l.is_dir, l.text.as_str()))
        .collect();
    assert_eq!(
        added,
        [
            (0, "src/new.rs", false, "src/new.rs"),
            (1, "beds/north.csv", false, "beds/north.csv"),
            (1, ".git", true, ".git contents (1 file)"),
        ]
    );
    assert_eq!(g.removed[0].folder, 1);
    assert!(g.removed[0].is_dir);
    assert_eq!(g.removed[0].text, "Remove folder old (2 files)");
}

#[test]
fn the_button_counts_files_like_the_counts_row() {
    let p = preview(
        Direction::Push,
        vec![
            Change::Add(file("a")),
            Change::RemoveDir {
                rel: "old".into(),
                files: 2,
                ignored: 3,
            },
        ],
    );
    assert_eq!(file_count(&p), 6);
    assert_eq!(confirm_label(&p, "Desk"), "Push 6 file changes to Desk");
    let one = preview(Direction::Pull, vec![Change::Add(file("a"))]);
    assert_eq!(confirm_label(&one, "Desk"), "Pull 1 file change from Desk");
}

#[test]
fn a_new_folder_is_not_counted_as_a_file() {
    let folder = |rel: &str| {
        let kind = Kind::Dir;
        Change::Add(Entry {
            rel: rel.into(),
            kind,
        })
    };
    let changes = vec![
        folder(".git"),
        Change::Add(file(".git/HEAD")),
        folder(".git/objects"),
        folder("docs"),
        Change::Add(file("docs/plan.md")),
    ];
    let p = preview(Direction::Push, changes);
    assert_eq!(confirm_label(&p, "Desk"), "Push 2 file changes to Desk");
    let added = group(&p, "Desk").added;
    // What is new inside .git is one line, and its folders go unsaid.
    let says = held("Added", p.counts().added, &added);
    assert_eq!(says, "2 files, 1 folder");
    assert_eq!(added.last().unwrap().text, ".git contents (1 file)");

    let empty = Change::RemoveDir {
        rel: "old".into(),
        files: 0,
        ignored: 0,
    };
    let p = preview(Direction::Pull, vec![folder("new"), empty]);
    assert_eq!(confirm_label(&p, "Desk"), "Pull 2 folder changes from Desk");
    let g = group(&p, "Desk");
    assert_eq!(held("Added", 0, &g.added), "1 folder");
    assert_eq!(held("Removed", 0, &g.removed), "1 folder");
}

#[test]
fn a_skipped_name_is_listed_once_and_summed_up_on_top() {
    let p = preview(Direction::Push, vec![]);
    assert_eq!(skipped(&p), ["aux.txt is reserved on Windows."]);
    let w = warnings(&p, "Desk");
    assert_eq!(w, ["1 file can't be copied to Desk and will be skipped."]);
}

#[test]
fn a_name_left_in_place_is_listed_but_not_counted_as_skipped() {
    let mut p = preview(Direction::Pull, vec![]);
    let why = "`CON.txt` is a reserved name on Windows. The copy on Windows can't have it, so \
               it is left in place.";
    p.folders[0].skipped.clear();
    p.folders[0].left_in_place = vec![("CON.txt".into(), why.into())];
    assert_eq!(skipped(&p), [why.replace('`', "")]);
    assert!(warnings(&p, "Desk").is_empty(), "nothing happens to it");
}

#[test]
fn noise_roots_match_whole_names_only() {
    assert_eq!(lump(".git/HEAD"), Some(".git"));
    assert_eq!(lump(".git"), Some(".git"));
    assert_eq!(lump(".github/workflows"), None);
}
