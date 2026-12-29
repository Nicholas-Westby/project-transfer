//! A transfer's preview, open, for the tests of its lists: the keyboard
//! in a list, and what a screen reader is told of its lines.

use super::a11y::focused_name;
use super::seed::file;
use super::{FakeBackend, sample_preview, ui_harness};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, Node};
use project_transfer::core::{Action, TransferState};
use project_transfer::manifest::Change;
use project_transfer::model::Direction;
use project_transfer::transfer::Preview;
use project_transfer::ui::App;
use project_transfer::viewer::{Copies, FileAsk, Opener};
use std::path::PathBuf;
use std::sync::Arc;

pub type H = Harness<'static, App>;

/// What the sheet and the list's description say of the keys.
pub const KEYS: &str =
    "Up and Down move through the lines. Space ticks or unticks one. Enter opens its file.";

pub fn id(n: u128) -> uuid::Uuid {
    uuid::Uuid::from_u128(n)
}

/// Why `only_skipped` leaves its file out, as its line says it.
pub const SKIPPED: &str = "README.md: It differs only by case from readme.md, which the copy on \
                           Windows already has.";

/// Leaves nothing to go in `p` but a file that is skipped.
pub fn only_skipped(p: &mut Preview) {
    for f in &mut p.folders {
        f.plan.changes.clear();
        f.skipped.clear();
        f.unticked.clear();
        f.newer.clear();
    }
    p.left_out.clear();
    let why = "It differs only by case from `readme.md`, which the copy on Windows already has.";
    p.folders[0].skipped = vec![("README.md".into(), why.into())];
}

/// The sample push preview, open, after `change`.
pub fn preview(change: impl FnOnce(&mut Preview)) -> (Arc<FakeBackend>, H) {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let mut p = sample_preview(s);
        change(&mut p);
        s.transfer = TransferState::Ready(p);
    });
    let h = ui_harness(fake.clone());
    (fake, h)
}

pub fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run();
}

/// Every stop Tab makes, once round, by name.
pub fn stops(h: &mut H) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..60 {
        press(h, Key::Tab);
        let at = focused_name(h);
        if seen.first() == Some(&at) {
            break;
        }
        seen.push(at);
    }
    seen
}

/// Puts the keyboard on the list called `list`, as Tab does.
pub fn enter(h: &mut H, list: &str) {
    h.get_by_role_and_label(Role::List, list).focus();
    h.run();
}

pub fn tick(rel: &str, ticked: bool) -> Action {
    Action::Tick {
        project: id(10),
        folder: id(20),
        rel: rel.into(),
        ticked,
    }
}

/// What opening `rel` in the sample preview's first folder asks for.
pub fn open(rel: &str, copies: Copies) -> Action {
    Action::OpenFile(FileAsk {
        peer: id(2),
        project: id(10),
        folder: id(20),
        local_root: PathBuf::from("/Users/jdoe/Dev/garden-planner/app"),
        rel: rel.into(),
        copies,
        opener: Opener::Preview(Direction::Push),
    })
}

pub fn button<'a>(h: &'a H, name: &'a str) -> Node<'a> {
    h.get_by_role_and_label(Role::Button, name)
}

/// Has `p` add two files over ones that the other computer has in other
/// case, the second of them newer there.
pub fn in_other_case(p: &mut Preview) {
    let beds = ("docs/Beds.md", "docs/beds.md");
    over(p, [beds, ("docs/Soil.md", "docs/soil.md")]);
}

/// The same with names that only a Mac's disk takes for one. The second two
/// look alike.
pub fn in_other_spelling(p: &mut Preview) {
    let paths = ("docs/Fusswege.md", "docs/Fu\u{df}wege.md");
    over(p, [paths, ("docs/Caf\u{e9}.md", "docs/Cafe\u{301}.md")]);
}

fn over(p: &mut Preview, both: [(&str, &str); 2]) {
    let f = &mut p.folders[0];
    let adds = both.map(|(new, _)| Change::Add(file(new)));
    f.plan.changes.splice(0..0, adds);
    f.over = Arc::new(both.map(|(new, old)| (new.into(), old.into())).into());
    f.unproven = Arc::new(both.map(|(new, _)| new.into()).into());
    for marked in [&mut f.newer, &mut f.unticked] {
        marked.insert(both[1].0.into());
    }
}
