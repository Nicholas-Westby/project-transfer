use super::super::super::listed::Listed;
use super::*;
use crate::manifest::Plan;
use crate::transfer::preview::tests::preview;
use uuid::Uuid;

const FILE: Kind = Kind::File {
    size: 1,
    mtime_ms: 1,
    exec: false,
};

fn at(rel: &str, kind: Kind) -> Entry {
    let rel = rel.into();
    Entry { rel, kind }
}

fn add(rel: &str) -> Change {
    Change::Add(at(rel, FILE))
}

fn folder(rel: &str) -> Change {
    Change::Add(at(rel, Kind::Dir))
}

fn update(rel: &str) -> Change {
    Change::Update {
        entry: at(rel, FILE),
        dest_newer: false,
    }
}

fn gone(rel: &str, files: u64, ignored: u64) -> Change {
    Change::RemoveDir {
        rel: rel.into(),
        files,
        ignored,
    }
}

/// A preview of `changes`, and the files in them that both held.
fn plan(some: bool, changes: Vec<Change>, held: &[&str]) -> Preview {
    let mut p = preview(vec![Plan {
        changes,
        needs_hash: vec![],
    }]);
    p.request.only_chosen = some;
    let f = &mut p.folders[0];
    let print = |rel: &&str| (rel.to_string(), print_of(&at(rel, FILE)).unwrap());
    f.before = held.iter().map(print).collect();
    if some {
        f.untick_all();
    }
    p
}

fn list(files: &[(&str, Edit)]) -> Vec<Listed> {
    let one = |(rel, edit): &(&str, Edit)| Listed {
        folder: Uuid::nil(),
        rel: rel.to_string(),
        edit: *edit,
    };
    files.iter().map(one).collect()
}

fn seen(files: &[(&str, Edit)], left: &[(&str, Edit)]) -> Seen {
    Seen {
        files: list(files),
        left: list(left),
        ..Default::default()
    }
}

/// What goes once `seen` ticked `p`.
fn goes(seen: &Seen, p: &mut Preview) -> Vec<String> {
    seen.tick(p);
    p.folders[0].chosen().map(|c| c.rel().to_owned()).collect()
}

fn names(all: &[&str]) -> std::collections::BTreeSet<String> {
    all.iter().map(|rel| rel.to_string()).collect()
}

use Edit::{Added, Changed, Removed};

#[test]
fn chosen_files_go_with_the_folders_they_are_in_and_nothing_else() {
    let changes = vec![
        folder("new"),
        add("new/a.txt"),
        folder("new/deep"),
        add("new/deep/b.txt"),
        folder("empty"),
        update("notes.md"),
        Change::TimestampOnly(at("touched.md", FILE)),
        Change::RemoveFile("old.md".into()),
    ];
    let mut p = plan(true, changes, &[]);
    let asked = seen(&[("new/a.txt", Added), ("old.md", Removed)], &[]);
    assert_eq!(goes(&asked, &mut p), ["new", "new/a.txt", "old.md"]);
    assert!(p.folders[0].held.is_empty());
}

/// The number of files is no sign of which they are: the other computer
/// removed one that was ticked, and what is left is the one that wasn't.
#[test]
fn a_removed_folder_goes_only_for_the_files_that_are_in_it_by_now() {
    let both = [("old/a", Removed), ("old/b", Removed)];
    let now = |held: &[&str]| plan(true, vec![gone("old", held.len() as u64, 0)], held);
    assert_eq!(
        goes(&seen(&both, &[]), &mut now(&["old/a", "old/b"])),
        ["old"]
    );
    assert_eq!(goes(&seen(&both, &[]), &mut now(&["old/b"])), ["old"]);
    let one = seen(&both[..1], &both[1..]);
    assert!(goes(&one, &mut now(&["old/b"])).is_empty());
    assert!(goes(&one, &mut now(&["old/a", "old/b"])).is_empty());
    // One of the two files there is new, and nobody listed it.
    let mut p = plan(true, vec![gone("old", 2, 0)], &["old/b"]);
    assert!(goes(&seen(&both, &[]), &mut p).is_empty());
    let mut p = plan(true, vec![gone("old", 2, 1)], &["old/a", "old/b"]);
    assert!(goes(&seen(&both, &[]), &mut p).is_empty(), "one is ignored");
}

/// Changed there since the check, whether that copy is the newer one or not.
#[test]
fn a_file_that_the_other_computer_changed_too_starts_unticked() {
    let asked = seen(
        &[("a.md", Changed), ("b.md", Changed), ("c.md", Changed)],
        &[],
    );
    for some in [true, false] {
        let changes = ["a.md", "b.md", "c.md"].map(update).into();
        let mut p = plan(some, changes, &["c.md"]);
        let f = &mut p.folders[0];
        f.newer = names(&["a.md"]);
        f.unproven = names(&["a.md", "b.md"]).into();
        assert_eq!(goes(&asked, &mut p), ["c.md"]);
        assert_eq!(p.folders[0].held, names(&["a.md", "b.md"]));
        // To choose one copy over the other is to know about it.
        let one = Seen {
            over: true,
            ..seen(&[("a.md", Changed)], &[])
        };
        p.request.only_chosen = true;
        assert_eq!(goes(&one, &mut p), ["a.md"]);
        assert!(p.folders[0].held.is_empty());
    }
}

/// One file was to go when the other computer had changed nothing. By now it
/// has removed a folder and a file, and added another.
#[test]
fn all_of_the_project_leaves_what_the_other_computer_did_since() {
    let changes = vec![
        update("one.md"),
        folder("lib"),
        add("lib/1"),
        add("lib/2"),
        add("gone.md"),
        folder("bare"),
        add("later.md"),
        Change::TimestampOnly(at("touched.md", FILE)),
        Change::RemoveFile("theirs.md".into()),
        gone("mine", 1, 1),
    ];
    let held = ["one.md", "lib/1", "lib/2", "gone.md", "mine/x"];
    let mut p = plan(false, changes, &held);
    let f = &mut p.folders[0];
    (f.newer, f.unproven) = (names(&["theirs.md"]), names(&["theirs.md", "mine"]).into());
    let all = goes(&seen(&[("one.md", Changed)], &[]), &mut p);
    assert_eq!(all, ["one.md", "bare", "later.md", "touched.md", "mine"]);
    let want = names(&["gone.md", "lib", "lib/1", "lib/2", "theirs.md"]);
    assert_eq!(p.folders[0].unticked, want);
    let held = names(&["gone.md", "lib/1", "lib/2", "theirs.md"]);
    assert_eq!(p.folders[0].held, held);
}

/// The rest of a list that was cut short: what its computer alone changed.
#[test]
fn a_cut_list_goes_with_the_rest_of_its_own_changes() {
    let changes = vec![
        folder("new"),
        add("new/a.txt"),
        add("gone there.md"),
        update("both.md"),
        update("listed.md"),
        update("left.md"),
        Change::TimestampOnly(at("touched.md", FILE)),
        update("lib/.git/HEAD"),
        Change::RemoveFile("lib/.git/theirs".into()),
        update(".git/HEAD"),
        folder(".git/refs"),
        Change::TimestampOnly(at(".git/config", FILE)),
        Change::RemoveFile("theirs.md".into()),
        Change::RemoveFile("gone here.md".into()),
        gone("old", 1, 0),
        gone("older", 1, 0),
    ];
    let held = [
        "gone there.md",
        "gone here.md",
        "left.md",
        "old/b/c",
        "older/x",
    ];
    let mut p = plan(true, changes, &held);
    let theirs = ["both.md", "lib/.git/theirs", "theirs.md"];
    p.folders[0].unproven = names(&theirs).into();
    let left = [("left.md", Changed), ("old/b/c", Removed)];
    let mut asked = seen(&[("listed.md", Changed)], &left);
    assert_eq!(goes(&asked, &mut p), ["listed.md"], "it had room for all");
    asked.cut = true;
    let want = [
        "new",
        "new/a.txt",
        "listed.md",
        ".git/HEAD",
        ".git/refs",
        ".git/config",
        "gone here.md",
        "older",
    ];
    assert_eq!(goes(&asked, &mut p), want);
    assert!(p.folders[0].held.is_empty(), "nothing that was asked for");
}

/// On a disk that holds `Read.md` and `read.md` for one, no line is about the
/// old name.
#[test]
fn a_name_in_another_case_is_the_sending_computers_own_change() {
    let old = print_of(&at("read.md", FILE)).unwrap();
    let p = || {
        let mut p = plan(true, vec![add("Read.md")], &[]);
        p.folders[0].before = [("Read.md".to_string(), old)].into();
        p
    };
    let cut = Seen {
        cut: true,
        ..Default::default()
    };
    assert_eq!(goes(&cut, &mut p()), ["Read.md"]);
    // It would take the old one along, which was to stay.
    let stays = seen(&[("Read.md", Added)], &[("read.md", Removed)]);
    assert!(goes(&stays, &mut p()).is_empty());
    let mut two = plan(
        true,
        vec![add("Read.md"), Change::RemoveFile("read.md".into())],
        &["read.md"],
    );
    assert_eq!(goes(&stays, &mut two), ["Read.md"], "the disk has both");
}

#[test]
fn nothing_goes_where_it_would_take_a_place_that_stays() {
    let x = |kind| Change::Replace {
        entry: at("x", kind),
    };
    // A folder where the other computer has a file.
    let up = || plan(true, vec![x(Kind::Dir), add("x/a"), add("x/b")], &["x"]);
    let a = ("x/a", Added);
    let all = seen(&[("x", Removed), a], &[("x/b", Added)]);
    assert_eq!(goes(&all, &mut up()), ["x", "x/a"]);
    assert!(goes(&seen(&[a], &[("x", Removed)]), &mut up()).is_empty());
    assert!(goes(&seen(&[a], &[]), &mut up()).is_empty(), "not listed");
    // A file where it has a folder, with one in it that was to stay.
    let down = || plan(true, vec![x(FILE)], &["x/a", "x/b"]);
    let (a, b) = (("x/a", Removed), ("x/b", Removed));
    assert_eq!(goes(&seen(&[("x", Added), a, b], &[]), &mut down()), ["x"]);
    assert!(goes(&seen(&[("x", Added), a], &[b]), &mut down()).is_empty());
}

/// Its files only make sense together, so one that the other computer
/// changed keeps all of them where they are.
#[test]
fn a_repository_goes_or_stays_as_one() {
    let changes = || {
        vec![
            update(".git/HEAD"),
            folder(".git/objects"),
            add(".git/objects/1"),
            folder(".git/refs"),
            Change::RemoveFile(".git/MERGE_HEAD".into()),
        ]
    };
    let asked = seen(&[(".git", Changed)], &[]);
    for some in [true, false] {
        let held = [".git/HEAD", ".git/MERGE_HEAD"];
        let mut p = plan(some, changes(), &held);
        assert_eq!(goes(&asked, &mut p).len(), 5);
        p.folders[0].unproven = names(&[".git/HEAD"]).into();
        assert!(goes(&asked, &mut p).is_empty());
        assert_eq!(p.folders[0].unticked, names(&[".git"]));
    }
    let left = seen(&[], &[(".git", Changed)]);
    assert!(goes(&left, &mut plan(true, changes(), &[])).is_empty());
}

/// A first push of a big project is one pass over it.
#[test]
fn a_hundred_thousand_lines_are_ticked_at_once() {
    let mut changes = Vec::new();
    for d in 0..10_000 {
        changes.push(folder(&format!("new{d}")));
        changes.extend((0..10).map(|n| add(&format!("new{d}/{n}.txt"))));
    }
    let mut p = plan(true, changes, &[]);
    let cut = Seen {
        cut: true,
        ..seen(&[], &[("new7/7.txt", Added)])
    };
    let start = std::time::Instant::now();
    assert_eq!(goes(&cut, &mut p).len(), 109_999);
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}
