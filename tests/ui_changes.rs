//! Checks for changes in the window: the star, the mark a checked starred
//! project carries in the list, the line above its transfer buttons, and
//! the part of Settings that turns them off.

mod ui_support;

use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, Checked};
use project_transfer::transfer::check::{Found, Newer};
use project_transfer::ui::App;
use project_transfer::ui::widgets::this_computer;
use std::sync::Arc;
use ui_support::seed::now_ms;
use ui_support::{FakeBackend, ui_harness};
use uuid::Uuid;

const PEER: &str = "Desktop Swift Heron";

/// The seed's garden-planner, shown first.
fn garden() -> Uuid {
    Uuid::from_u128(10)
}

/// The seed with garden-planner starred, its last check having found
/// `found` a few minutes ago. tide-tables was checked too, before its star
/// was taken away.
fn starred(found: Result<Found, String>) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    let ago = |found| Checked {
        at_ms: now_ms() - 3 * 60_000,
        found,
    };
    fake.update(|s| {
        s.me.watch.starred = vec![garden()];
        s.changes.checked.insert(garden(), ago(found));
        s.changes
            .checked
            .insert(Uuid::from_u128(11), ago(newer(2, 0)));
    });
    fake
}

/// Whether the star at the top of the project is on.
fn star_on(h: &Harness<'static, App>) -> bool {
    h.get_by_label("Star").accesskit_node().toggled() == Some(Toggled::True)
}

fn newer(here: u64, there: u64) -> Result<Found, String> {
    Ok(Found::Newer(Newer {
        here,
        there,
        description: None,
    }))
}

#[test]
fn a_starred_project_with_changes_is_marked_in_the_list() {
    let fake = starred(newer(1, 4));
    let mut h = ui_harness(fake);
    let me = this_computer();
    let said = format!("garden-planner. 1 file changed on {me} and 4 files on {PEER}.");
    h.get_by_role_and_label(Role::Button, &said);
    // Not starred: no mark.
    h.get_by_role_and_label(Role::Button, "tide-tables");
    // The rows with a box to tick keep it.
    h.get_by_label("Select").click();
    h.run();
    h.get_by_role_and_label(Role::CheckBox, &said);
    h.get_by_role_and_label(Role::CheckBox, "tide-tables");
}

#[test]
fn the_line_above_the_buttons_says_which_way_and_checks_again() {
    let fake = starred(newer(0, 4));
    let mut h = ui_harness(fake.clone());
    h.get_by_label(&format!(
        "4 files changed on {PEER}. Pull to bring the changes here."
    ));
    h.get_by_label("Checked 3 min ago");
    h.get_by_label("Check now").click();
    h.run();
    assert_eq!(fake.actions(), vec![Action::CheckChanges(Some(garden()))]);
}

#[test]
fn an_up_to_date_project_says_so() {
    let fake = starred(Ok(Found::Same));
    let h = ui_harness(fake);
    h.get_by_label(&format!("Up to date with {PEER}."));
    h.get_by_role_and_label(
        Role::Button,
        &format!("garden-planner. Up to date with {PEER}."),
    );
}

#[test]
fn a_project_the_other_computer_lacks_says_to_push() {
    let fake = starred(Ok(Found::NotThere { files: 3 }));
    let h = ui_harness(fake);
    let lacks = format!("{PEER} doesn't have this project yet.");
    h.get_by_label(&format!("{lacks} Push to send it there."));
    h.get_by_role_and_label(Role::Button, &format!("garden-planner. {lacks}"));
}

#[test]
fn a_check_that_failed_says_why() {
    let why = format!("{PEER} stopped answering. This happened in the connection to {PEER}.");
    let fake = starred(Err(why.clone()));
    let h = ui_harness(fake);
    h.get_by_label(&format!("Couldn't check for changes. {why}"));
    h.get_by_label("Tried 3 min ago");
    h.get_by_label(&format!(
        "garden-planner. Couldn't check for changes with {PEER}."
    ));
}

#[test]
fn while_checking_the_line_says_so() {
    let fake = starred(Ok(Found::Same));
    fake.update(|s| s.changes.checking = Some(garden()));
    let h = ui_harness(fake);
    h.get_by_label("Checking…");
    assert!(h.query_by_label("Check now").is_none());
    // By the list's heading, in place of the button that checks them all.
    h.get_by_label("Checking for changes");
    assert!(h.query_by_label("Check starred projects now").is_none());
}

#[test]
fn an_offline_computer_cant_be_checked() {
    let fake = starred(newer(0, 4));
    fake.update(|s| s.peers[0].online = false);
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Check now").click();
    h.get_by_label("Check starred projects now").click();
    h.run();
    assert!(fake.actions().is_empty());
}

#[test]
fn the_list_heading_checks_every_starred_project() {
    let fake = starred(Ok(Found::Same));
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Check starred projects now").click();
    h.run();
    assert_eq!(fake.actions(), vec![Action::CheckChanges(None)]);
}

#[test]
fn the_star_stars_and_unstars() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    // No project has a star yet: the line offers one and says what it does.
    assert!(h.query_by_label("Check starred projects now").is_none());
    h.get_by_label(&format!(
        "Star to check this project for changes with {PEER}"
    ))
    .click();
    h.run();
    assert!(!star_on(&h));
    h.get_by_label("Star").click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::Star(garden(), true), Action::Star(garden(), true)]
    );

    fake.update(|s| s.me.watch.starred = vec![garden()]);
    h.run();
    assert!(star_on(&h));
    h.get_by_label("Not checked for changes yet.");
    h.get_by_label("Star").click();
    h.run();
    assert_eq!(fake.actions()[2], Action::Star(garden(), false));
}

#[test]
fn with_checks_off_nothing_about_them_shows() {
    let fake = starred(newer(0, 4));
    fake.update(|s| s.me.watch.on = false);
    let h = ui_harness(fake);
    h.get_by_role_and_label(Role::Button, "garden-planner");
    for gone in ["Star", "Check now", "Check starred projects now"] {
        assert!(h.query_by_label(gone).is_none(), "{gone}");
    }
    assert!(h.query_by_label_contains("changed on").is_none());
}

#[test]
fn settings_turn_checks_off_and_change_how_often() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Settings").click();
    h.run();
    h.get_by_label_contains("Starred projects are compared with the computer");
    // Cancel keeps things as they were.
    h.get_by_label("1 hour").click();
    h.run();
    h.get_by_label("Cancel").click();
    h.run();
    assert!(fake.actions().is_empty());

    h.get_by_label("Settings").click();
    h.run();
    h.get_by_label("30 min").click();
    h.run();
    h.get_by_label("Save settings").click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::SetWatch {
            on: true,
            every_min: 30
        }]
    );

    h.get_by_label("Settings").click();
    h.run();
    h.get_by_label("Check starred projects for changes").click();
    h.run();
    h.get_by_label("Save settings").click();
    h.run();
    assert_eq!(
        fake.actions()[1],
        Action::SetWatch {
            on: false,
            every_min: 15
        }
    );
}
