//! The proofs of what is said of a transfer's preview.

use super::cores::{Other, both, read, tree, write};
use super::desk::Desk;
use super::transfers::over;
use std::collections::BTreeMap;

const HERE: &str = "src/Garden";
const THERE: &str = "Dev/Garden";

/// What of Garden changes on the computer that has the newer copy: two files
/// more, one changed and one gone.
fn change(on: (&tempfile::TempDir, &str)) {
    for (name, text) in [
        ("beds.txt", "blue tulips"),
        ("new/plan.txt", "a pond"),
        ("new/list.txt", "stones"),
    ] {
        write(on.0, &format!("{}/{name}", on.1), text);
    }
    std::fs::remove_file(on.0.path().join(on.1).join("shed.txt")).unwrap();
}

/// The open preview of a push of those changes, or of a pull.
fn preview(push: bool) -> (Desk, Other) {
    let (mut d, there, _) = both(&[("beds.txt", "red roses"), ("shed.txt", "a rake")]);
    match push {
        true => change((&d.dir, HERE)),
        false => change((&there.dir, THERE)),
    }
    open(&mut d, push);
    (d, there)
}

fn open(d: &mut Desk, push: bool) {
    d.press(if push {
        "Push to Shed"
    } else {
        "Pull from Shed"
    });
    d.until("the preview", |d| d.says("Ignore files…"));
}

fn copies(d: &Desk, there: &Other) -> [BTreeMap<String, String>; 2] {
    [tree(&d.dir, HERE), tree(&there.dir, THERE)]
}

fn start(d: &mut Desk, push: bool) {
    d.press_like(if push { "Push 4 " } else { "Pull 4 " });
    over(d);
}

pub fn preview_moves_nothing() {
    for push in [true, false] {
        let (mut d, there) = preview(push);
        let shown = copies(&d, &there);
        assert_ne!(shown[0], shown[1]);
        // Looking on doesn't start it either.
        for _ in 0..40 {
            d.rest();
        }
        let old = &shown[usize::from(push)];
        assert_eq!(old["beds.txt"], "red roses");
        assert_eq!(old.len(), 2);
        assert_eq!(copies(&d, &there), shown);
    }
}

pub fn preview_counts() {
    for push in [true, false] {
        let (mut d, there) = preview(push);
        for count in ["2 added", "1 changed", "1 removed"] {
            assert!(d.says(count), "{count} is not in\n{}", d.all());
        }
        let at = usize::from(push);
        let before = copies(&d, &there)[at].clone();
        start(&mut d, push);
        let after = copies(&d, &there)[at].clone();
        let new = after.keys().filter(|k| !before.contains_key(*k)).count();
        let gone = before.keys().filter(|k| !after.contains_key(*k)).count();
        let changed = |(k, v): &(&String, &String)| before.get(*k).is_some_and(|b| b != *v);
        let changed = after.iter().filter(changed).count();
        assert_eq!((new, changed, gone), (2, 1, 1));
    }
}

pub fn unticked_stays_this_time() {
    let (mut d, there) = preview(true);
    d.press("beds.txt");
    d.press_like("Push 3 ");
    over(&mut d);
    assert_eq!(tree(&there.dir, THERE)["beds.txt"], "red roses");
    assert_eq!(tree(&there.dir, THERE)["new/plan.txt"], "a pond");
    // The next preview has it again, to go unless it is unticked anew.
    open(&mut d, true);
    assert!(d.ticked("beds.txt"));
}

pub fn changed_file_shows_both_copies() {
    let (mut d, _there) = preview(true);
    assert!(!d.says("red roses"));
    d.press("Open beds.txt");
    d.until("both copies", |d| {
        d.says("blue tulips") && d.says("red roses")
    });
}

pub fn ignore_files_holds_on() {
    let (mut d, there) = preview(true);
    d.press("Ignore files…");
    d.enter("Pattern", "*.txt");
    d.press("Add to ignore list");
    d.until("the preview without them", |d| {
        d.says("Ignore files…") && !d.says("beds.txt")
    });
    d.press_like(if d.on(|n| n == "Cancel").is_some() {
        "Cancel"
    } else {
        "Done"
    });
    let before = tree(&there.dir, THERE);
    write(&d.dir, "src/Garden/beds.txt", "daisies");
    write(&d.dir, "src/Garden/beds.md", "daisies");
    d.press("Push to Shed");
    d.until("the next preview", |d| {
        d.on(|n| n.starts_with("Push 1 ")).is_some()
    });
    d.press_like("Push 1 ");
    over(&mut d);
    let mut after = tree(&there.dir, THERE);
    assert_eq!(after.remove("beds.md").as_deref(), Some("daisies"));
    assert_eq!(after, before);
}

pub fn explain_says_why() {
    let (mut d, _there, _) = both(&[("beds.txt", "red roses")]);
    write(&d.dir, "src/Garden/node_modules/pump.js", "drip");
    write(&d.dir, "src/Garden/beds.txt", "blue tulips");
    open(&mut d, true);
    d.press("Explain a path…");
    d.enter("Relative path", "node_modules/pump.js");
    d.press("Check path");
    let rule = "Ignored · Built-in pattern · node_modules/";
    d.until("the rule", |d| d.says(rule));
    // A file that goes has none.
    d.enter("Relative path", "beds.txt");
    d.press("Check path");
    d.until("the other answer", |d| !d.says(rule));
}

pub fn go_starts() {
    for push in [true, false] {
        let (mut d, there) = preview(push);
        let [here_before, there_before] = copies(&d, &there);
        start(&mut d, push);
        let [here, there] = copies(&d, &there);
        assert_eq!(here, there);
        let from = if push { here_before } else { there_before };
        assert_eq!(here, from);
    }
}

pub fn cancel_changes_nothing() {
    for push in [true, false] {
        let (mut d, there) = preview(push);
        let before = copies(&d, &there);
        d.press("Cancel");
        for _ in 0..40 {
            d.rest();
        }
        assert!(!d.says("Ignore files…"), "the preview has gone");
        assert_eq!(copies(&d, &there), before);
        assert_eq!(
            read(&d.dir, "src/Garden/beds.txt"),
            before[0].get("beds.txt").cloned()
        );
    }
}
