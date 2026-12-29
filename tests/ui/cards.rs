//! The files the last check found, on a project's page: what their buttons
//! ask for, and when they leave it to the preview.

use crate::cards_sides::with_list;
use crate::ui_support::shots::home::listed;
use crate::ui_support::{FakeBackend, sample_preview, ui_harness};
use egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, TransferState};
use project_transfer::manifest::Change;
use project_transfer::model::Direction;
use project_transfer::transfer::TransferRequest;
use project_transfer::transfer::changed::Edit;
use project_transfer::transfer::seen::Seen;
use project_transfer::ui::App;
use project_transfer::viewer::Copies;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) type H = Harness<'static, App>;

const PUSH: &str = "Push 2 changes, delete 1 file on Desktop Swift Heron";

pub(crate) fn click(h: &mut H, name: &str) {
    h.get_by_label(name).click();
    h.run_ok();
}

/// What the one action asked for.
pub(crate) fn asked(fake: &FakeBackend) -> (TransferRequest, Option<Seen>) {
    match &fake.actions()[..] {
        [Action::Transfer(req, seen)] => (req.clone(), Some(seen.clone())),
        all => panic!("{all:?}"),
    }
}

pub(crate) fn names(seen: &Seen) -> Vec<&str> {
    seen.files.iter().map(|l| l.rel.as_str()).collect()
}

/// Only this computer changed something, so nothing there is lost by it.
#[test]
fn with_changes_on_one_side_it_is_a_push_as_ever() {
    let fake = with_list(|l| {
        l.both.clear();
        l.there.clear();
    });
    let mut h = ui_harness(fake.clone());
    click(&mut h, PUSH);
    let (req, seen) = asked(&fake);
    assert_eq!(req.direction, Direction::Push);
    assert!(!req.only_chosen && !req.send_everything);
    let seen = seen.unwrap();
    assert!(!seen.review);
    let all = [
        "src/beds/layout.rs",
        "src/beds/rotation.rs",
        "docs/old-sketch.md",
    ];
    assert_eq!(names(&seen), all);
}

/// It would replace or be replaced, which its own buttons are for.
#[test]
fn a_file_changed_on_both_stays_out_of_the_others_push() {
    let fake = with_list(|l| l.there.clear());
    let mut h = ui_harness(fake.clone());
    h.get_by_label_contains("The rest stays as it is, and so do the commands.");
    click(&mut h, PUSH);
    let (req, seen) = asked(&fake);
    assert!(req.only_chosen);
    assert_eq!(names(&seen.unwrap()).len(), 3);
}

/// The preview has the ticks as they were made here.
#[test]
fn what_was_unticked_in_a_folded_list_stays_unticked_in_the_review() {
    let fake = listed(45);
    let mut h = ui_harness(fake.clone());
    h.get_by_label_contains("docs/old-sketch.md, removed")
        .click();
    h.run_ok();
    click(&mut h, "Review 47 changes…");
    let (req, seen) = asked(&fake);
    let seen = seen.unwrap();
    assert!(req.only_chosen && seen.review);
    assert!(seen.files.len() == 47 && !names(&seen).contains(&"docs/old-sketch.md"));
    // It says so, as a folder may go that has it in it.
    assert_eq!(seen.left[0].rel, "docs/old-sketch.md");
}

#[test]
fn an_unticked_line_stays_and_the_button_counts_without_it() {
    let fake = listed(0);
    let mut h = ui_harness(fake.clone());
    let removed = h.get_by_label_contains("docs/old-sketch.md, removed");
    removed.click();
    h.run_ok();
    h.get_by_label("Only the ticked lines go. Everything else stays as it is.");
    click(&mut h, "Push 2 changes to Desktop Swift Heron");
    let (req, seen) = asked(&fake);
    assert!(req.only_chosen);
    let rest = ["src/beds/layout.rs", "src/beds/rotation.rs"];
    assert_eq!(names(&seen.unwrap()), rest);
}

/// What isn't in sight goes through the preview.
#[test]
fn lines_that_are_folded_away_are_reviewed_first() {
    let fake = listed(45);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Review 48 changes…");
    let (_, seen) = asked(&fake);
    assert!(seen.unwrap().review);
}

/// Its line can't say how much of a history goes.
#[test]
fn a_repository_that_goes_is_reviewed_first() {
    let fake = listed(0);
    fake.update(|s| {
        let id = s.projects[0].id;
        let list = Arc::make_mut(&mut s.changes.checked.get_mut(&id).unwrap().list);
        list.here.truncate(1);
        list.here[0].rel = ".git".into();
        list.here[0].edit = Edit::Removed;
    });
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Review 1 change…");
    assert!(asked(&fake).1.unwrap().review);
}

#[test]
fn a_file_changed_on_both_is_always_reviewed() {
    let fake = listed(0);
    let mut h = ui_harness(fake.clone());
    h.get_by_label_contains("Replace the copy on this computer…")
        .click();
    h.run_ok();
    let (req, seen) = asked(&fake);
    assert_eq!(req.direction, Direction::Pull);
    let seen = seen.unwrap();
    assert!(seen.review && seen.over && req.only_chosen);
    assert_eq!(names(&seen), ["Cargo.toml"]);
}

/// Which copy stays is a question only the two copies can answer.
#[test]
fn both_copies_show_before_one_replaces_the_other() {
    let fake = listed(0);
    let mut h = ui_harness(fake.clone());
    h.get_by_label_contains("Replace the copy on this computer…")
        .click();
    h.run_ok();
    let (req, seen) = asked(&fake);
    let folder = seen.unwrap().files[0].folder;
    fake.update(|s| {
        let mut p = sample_preview(s);
        p.request = req;
        assert_eq!(p.folders[0].folder, folder);
        let changes = &mut p.folders[0].plan.changes;
        let Some(Change::Update { entry, .. }) =
            changes.iter_mut().find(|c| c.rel() == "README.md")
        else {
            panic!("{changes:?}")
        };
        entry.rel = "Cargo.toml".into();
        s.transfer = TransferState::Ready(p);
    });
    h.run_steps(5);
    let opened: Vec<_> = fake
        .actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::OpenFile(ask) => Some((ask.rel, ask.copies)),
            _ => None,
        })
        .collect();
    assert_eq!(opened, [("Cargo.toml".to_string(), Copies::Both)], "once");
}

/// Most are over before a sheet about them could be read.
#[test]
fn a_push_from_the_list_gets_a_sheet_only_once_it_takes_a_while() {
    let quiet = Duration::from_millis(500);
    for _ in 0..20 {
        let fake = listed(0);
        let mut h = ui_harness(fake.clone());
        let start = Instant::now();
        click(&mut h, PUSH);
        fake.update(|s| s.transfer = TransferState::Preparing);
        h.run_steps(2);
        let sheet = h.query_by_label("Comparing folders").is_some();
        let said = h.query_by_label("Pushing…").is_some();
        if start.elapsed() >= quiet {
            // Too busy a computer to tell.
            continue;
        }
        assert!(said && !sheet, "said: {said}, sheet: {sheet}");
        let again = h.get_by_label(PUSH);
        assert!(again.accesskit_node().is_disabled(), "it runs");
        std::thread::sleep(quiet);
        h.run_steps(2);
        h.get_by_label("Comparing folders");
        return;
    }
    panic!("no look within half a second");
}

/// Its own transfer is why the list changed, so nothing asks about it.
#[test]
fn after_its_own_transfer_the_new_list_keeps_what_was_left_out() {
    let fake = listed(0);
    let mut h = ui_harness(fake.clone());
    h.get_by_label_contains("docs/old-sketch.md, removed")
        .click();
    h.run_ok();
    click(&mut h, "Push 2 changes to Desktop Swift Heron");
    fake.update(|s| {
        let id = s.projects[0].id;
        let c = s.changes.checked.get_mut(&id).unwrap();
        let sent = |rel: &str| rel.starts_with("src/beds");
        Arc::make_mut(&mut c.list).here.retain(|l| !sent(&l.rel));
    });
    h.run_ok();
    assert!(h.query_by_label("Show the new list").is_none());
    assert!(h.query_by_label_contains("layout.rs, changed").is_none());
    let left = h.get_by_label_contains("docs/old-sketch.md, removed");
    assert_eq!(left.accesskit_node().toggled(), Some(Toggled::False));
}

/// A new list never changes ticks its user made, nor what a click that is
/// under way sends.
#[test]
fn a_new_list_waits_for_ticks_and_takes_no_click_at_once() {
    let fake = listed(0);
    let mut h = ui_harness(fake.clone());
    let shorter = |drop: usize| {
        fake.update(|s| {
            let id = s.projects[0].id;
            let c = s.changes.checked.get_mut(&id).unwrap();
            Arc::make_mut(&mut c.list).here.remove(drop);
        });
    };
    shorter(0);
    h.run_steps(3);
    let push = h.get_by_label("Push 1 change, delete 1 file on Desktop Swift Heron");
    assert!(push.accesskit_node().is_disabled(), "it just changed");
    h.get_by_label_contains("src/beds/rotation.rs, new").click();
    h.run_steps(3);
    shorter(1);
    h.run_steps(3);
    // The old list, which sends nothing without a look.
    h.get_by_label_contains("docs/old-sketch.md, removed");
    click(&mut h, "Show the new list");
    assert!(h.query_by_label_contains("docs/old-sketch.md").is_none());
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}

/// Without a record of what both had, nobody can say who changed what.
#[test]
fn with_no_record_the_plain_buttons_stay() {
    let fake = listed(0);
    fake.update(|s| {
        let id = s.projects[0].id;
        let c = s.changes.checked.get_mut(&id).unwrap();
        Arc::make_mut(&mut c.list).recorded = false;
    });
    let h = ui_harness(fake);
    h.get_by_label("Push to Desktop Swift Heron");
    assert!(h.query_by_label("Changed on both").is_none());
}
