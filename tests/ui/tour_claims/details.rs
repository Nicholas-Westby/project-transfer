//! The proofs of what is said of Sync details.

use super::cores::{Other, makes, tree, two, write};
use super::desk::Desk;
use super::editor::chain;
use crate::core_support::wait;
use project_transfer::core::{Action, AppCore};
use project_transfer::model::{Command, ProjectId};

/// Garden here alone, with a second folder, a description and commands, one
/// of them for Shed to run, and its details synced with Shed.
fn details() -> (Desk, Other, ProjectId) {
    let (mut d, there) = two();
    let garden = d.project("Garden", &[("beds.txt", "roses")]);
    write(&d.dir, "src/Plans/2027.txt", "more roses");
    let plans = d.path().join("src/Plans");
    d.act(Action::AddFolder(garden, plans));
    d.act(Action::SetDescription(garden, "What grows where".into()));
    let [_, weed] = ["Water", "Weed"].map(|c| d.command(garden, makes(c, "bed")));
    d.allow(garden, weed, &there);
    d.show(garden);
    chain(&mut d, garden, "Start a bed", &["Water"]);
    d.press("Sync details with Shed");
    comes(&there.core, garden, "Water");
    d.rest();
    (d, there, garden)
}

/// Shed adds to all of it, and the details are synced again from here.
fn again(d: &mut Desk, there: &Other, garden: ProjectId) {
    write(&there.dir, "src/Tools/rake.txt", "in the shed");
    for more in [
        Action::AddFolder(garden, there.dir.path().join("src/Tools")),
        Action::SetDescription(garden, "What grows where, by bed".into()),
        Action::AddCommand(garden, makes("Feed", "feed")),
    ] {
        there.core.act(more);
        there.core.settle();
    }
    d.press("Sync details with Shed");
    comes(&d.core, garden, "Feed");
    d.rest();
}

/// Waits for `command`, as the commands are what comes last.
fn comes(core: &AppCore, garden: ProjectId, command: &str) {
    wait(core, command, |s| {
        let p = s.project(garden);
        p.is_some_and(|p| p.commands.iter().any(|c| c.label == command))
    });
}

/// The folders, the description and the commands that `core` has of `garden`.
/// Of a command that stays on the other computer there may be a trace, and
/// not a word of it.
fn held(core: &AppCore, garden: ProjectId) -> (Vec<String>, String, Vec<String>) {
    let s = core.state();
    let p = s.project(garden).unwrap();
    let words = |c: &Command| [&c.label, &c.line, &c.description].map(|w| w.clone());
    let (gone, there): (Vec<&Command>, _) = p.commands.iter().partition(|c| c.deleted);
    let left = gone.into_iter().map(words).collect::<Vec<_>>().concat();
    assert!(left.concat().is_empty(), "{left:?}");
    let folders = p.folders.iter().map(|f| f.name.clone()).collect();
    let commands = there.into_iter().map(|c| words(c).join(" ")).collect();
    (folders, p.description.text.clone(), commands)
}

pub fn details_go_both_ways() {
    let (mut d, there, garden) = details();
    let (folders, about, commands) = held(&there.core, garden);
    assert_eq!(folders, ["Garden", "Plans"]);
    assert_eq!(about, "What grows where");
    assert_eq!(commands, ["Water mkdir bed "]);
    again(&mut d, &there, garden);
    let (folders, about, commands) = held(&d.core, garden);
    assert_eq!(folders, ["Garden", "Plans", "Tools"]);
    assert_eq!(about, "What grows where, by bed");
    assert!(
        commands.contains(&"Feed mkdir feed ".into()),
        "{commands:?}"
    );
}

pub fn details_move_no_file() {
    let (mut d, there, garden) = details();
    again(&mut d, &there, garden);
    let files = |all: std::collections::BTreeMap<String, String>| Vec::from_iter(all.into_keys());
    assert_eq!(files(tree(&there.dir, "Dev")), [""; 0]);
    assert_eq!(files(tree(&there.dir, "src")), ["Tools/rake.txt"]);
    assert_eq!(files(tree(&d.dir, "Dev")), [""; 0]);
    let here = ["Garden/beds.txt", "Plans/2027.txt"];
    assert_eq!(files(tree(&d.dir, "src")), here);
}
