//! A folder whose name changed only in case, on a disk that holds one name
//! whatever its case: it stays one folder, so what it no longer holds on
//! the other computer needs removal lines of its own.

use super::tests::{d, f, holdable, holdable_with, link, man, names, rels};
use super::*;

fn removals(h: &Holdable) -> Vec<String> {
    let all = rels(&h.plan);
    all.into_iter().filter(|r| r.starts_with('-')).collect()
}

#[test]
fn a_folder_renamed_only_in_case_loses_what_the_source_no_longer_has_in_it() {
    let src = man(
        vec![
            d("Data"),
            f("Data/kept.csv"),
            d("Data/Sub"),
            f("Data/Sub/x"),
        ],
        &[],
    );
    let dst = man(
        vec![
            d("data"),
            // Under another spelling: written over, so no removal.
            f("data/Kept.csv"),
            f("data/scratch.csv"),
            d("data/sub"),
            f("data/sub/x"),
            f("data/sub/y"),
            d("data/old"),
            f("data/old/a"),
            f("data/old/b"),
            d("data/old/deep"),
            f("data/old/deep/c"),
        ],
        &[("data", 4), ("data/old", 3), ("data/old/deep", 1)],
    );
    let h = holdable(&src, &dst, Os::MacOs, Os::MacOs);
    // As a plan lists removals: the deepest first, a folder for all in it.
    assert_eq!(
        rels(&h.plan),
        [
            "Data",
            "Data/Sub",
            "Data/Sub/x",
            "Data/kept.csv",
            "-data/sub/y",
            "-data/old",
            "-data/scratch.csv",
        ]
    );
    let old = h.plan.changes.iter().find(|c| c.rel() == "data/old");
    assert_eq!(
        old,
        Some(&Change::RemoveDir {
            rel: "data/old".into(),
            files: 3,
            ignored: 3,
        })
    );
    assert!(h.replaced.is_empty() && h.left_in_place.is_empty());

    // The same folder on a disk that tells case apart goes whole, as the
    // new spelling is another folder there.
    let h = holdable(&src, &dst, Os::MacOs, Os::Linux);
    let removals = rels(&h.plan);
    let removals: Vec<&String> = removals.iter().filter(|r| r.starts_with('-')).collect();
    assert_eq!(removals, ["-data"]);
}

/// What goes from such a folder is a removal like any other.
#[test]
fn what_a_renamed_folder_loses_is_held_to_the_rules_for_removals() {
    let src = man(vec![d("Data")], &[]);
    let dst = man(vec![d("data"), f("data/a\\b"), f("data/gone")], &[]);
    let h = holdable(&src, &dst, Os::MacOs, Os::MacOs);
    assert_eq!(rels(&h.plan), ["Data", "-data/gone"]);
    assert_eq!(names(&h.left_in_place), ["data/a\\b"]);
    // Nothing in it differs: nothing goes.
    let dst = man(vec![d("data")], &[("data", 2)]);
    let h = holdable(&src, &dst, Os::MacOs, Os::MacOs);
    assert_eq!(rels(&h.plan), ["Data"]);
}

/// Writing the file removes the folder and all it holds, ignored files
/// too, whatever lines stood for what is in it: so it is told as replaced,
/// as the same clash is outside such a folder, and gets no lines.
#[test]
fn a_folder_that_became_a_file_in_a_renamed_folder_is_told_as_replaced() {
    let src = man(vec![d("Data"), f("Data/thing")], &[]);
    let dst = man(
        vec![
            d("data"),
            d("data/thing"),
            f("data/thing/a"),
            f("data/thing/b"),
        ],
        &[("", 2), ("data", 2), ("data/thing", 2)],
    );
    let h = holdable(&src, &dst, Os::MacOs, Os::MacOs);
    assert_eq!(
        h.replaced,
        vec![Replaced {
            rel: "data/thing".into(),
            files: 4,
            ignored: 2,
            by: "a file".into(),
            was_folder: true,
        }]
    );
    assert_eq!(rels(&h.plan), ["Data", "Data/thing"]);
}

#[test]
fn a_file_that_became_a_folder_in_a_renamed_folder_is_told_as_replaced() {
    let src = man(vec![d("Data"), d("Data/thing"), f("Data/thing/x")], &[]);
    let dst = man(vec![d("data"), f("data/thing"), f("data/gone")], &[]);
    let h = holdable(&src, &dst, Os::MacOs, Os::MacOs);
    assert_eq!(
        h.replaced,
        vec![Replaced {
            rel: "data/thing".into(),
            files: 1,
            ignored: 0,
            by: "a folder".into(),
            was_folder: false,
        }]
    );
    assert_eq!(removals(&h), ["-data/gone"]);
}

/// Windows gets no link, so what it has in other case stays, as it does by the
/// same name. Told as replaced, it would seem to go.
#[test]
fn a_link_that_windows_skips_takes_nothing_s_place() {
    let src = man(vec![d("Data"), link("Data/Latest"), link("Docs")], &[]);
    let dst = man(
        vec![
            d("data"),
            d("data/latest"),
            f("data/latest/a"),
            d("docs"),
            f("docs/a"),
        ],
        &[],
    );
    let h = holdable(&src, &dst, Os::MacOs, Os::Windows);
    assert_eq!(rels(&h.plan), ["Data"]);
    assert_eq!(names(&h.skipped), ["Data/Latest", "Docs"]);
    assert_eq!(h.replaced, [] as [Replaced; 0]);
}

/// The ignore list names paths as the source spells them. Under the old
/// spelling the copy here listed them, and once the folder is renamed no
/// scan will: removing them now would take what the list is there to keep.
#[test]
fn what_the_ignore_list_leaves_out_under_the_new_spelling_stays() {
    let src = man(vec![d("Data"), f("Data/kept.csv"), d("Data/Sub")], &[]);
    let dst = man(
        vec![
            d("data"),
            f("data/kept.csv"),
            f("data/gone.txt"),
            f("data/local.env"),
            d("data/raw"),
            f("data/raw/mine.bin"),
            d("data/sub"),
            d("data/sub/cache"),
            f("data/sub/cache/c.bin"),
        ],
        &[],
    );
    let on = (Os::MacOs, Os::MacOs);
    let list = ["Data/raw/", "Data/local.env", "Data/Sub/cache/"];
    let h = holdable_with(&src, &dst, on, &list);
    assert_eq!(removals(&h), ["-data/gone.txt"]);
    assert!(h.replaced.is_empty() && h.left_in_place.is_empty());

    // A list that still goes by the old spelling names none of them.
    let old = ["data/raw/", "data/local.env", "data/sub/cache/"];
    let h = holdable_with(&src, &dst, on, &old);
    assert_eq!(
        removals(&h),
        [
            "-data/sub/cache",
            "-data/gone.txt",
            "-data/local.env",
            "-data/raw"
        ]
    );
}
