//! Pull files, the built-in command, on a computer ticked for it: the
//! offer pulls with a click, from its row, the project's Pull button or
//! several projects at once, and waits where a pull can't start.

use crate::ui_support::remote::{self, DESKTOP, OPS, pull_offer as offer};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, TransferState};
use project_transfer::model::{Direction, TransferKind};
use project_transfer::transfer::TransferRequest;
use project_transfer::ui::{App, Backend};
use std::sync::Arc;
use uuid::Uuid;

fn garden(fake: &FakeBackend) -> Uuid {
    fake.snapshot().projects[0].id
}

fn tick(h: &mut Harness<'static, App>, name: &str) {
    h.get_by_role_and_label(Role::CheckBox, name).click();
    h.run();
}

fn enabled(h: &Harness<'static, App>, button: &str) -> bool {
    let b = h.get_by_role_and_label(Role::Button, button);
    !b.accesskit_node().is_disabled()
}

fn says(h: &Harness<'static, App>, part: &str) -> bool {
    h.query_all_by_role(Role::Label)
        .any(|n| n.accesskit_node().value().is_some_and(|v| v.contains(part)))
}

/// The seed, with Desktop Swift Heron letting this computer pull
/// garden-planner's files and nothing else.
fn offered() -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(remote::pull_offered);
    fake
}

fn pull_of(project: Uuid) -> Action {
    Action::Prepare(TransferRequest {
        peer: DESKTOP,
        project,
        direction: Direction::Pull,
        send_everything: false,
        only_chosen: false,
    })
}

#[test]
fn the_computer_ticked_for_it_pulls_with_a_click() {
    let fake = offered();
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Built in, Pull files on Desktop Swift Heron");
    h.get_by_label("From Desktop Swift Heron to this computer");
    // What the other computer sent for a version that doesn't know it.
    assert!(!says(
        &h,
        "Update Project Transfer on this computer to use it."
    ));
    h.get_by_role_and_label(Role::Button, "Run Pull files")
        .click();
    h.run();
    assert_eq!(fake.actions(), vec![pull_of(garden(&fake))]);
}

#[test]
fn the_hosts_own_description_appears_beside_the_transfer_warning() {
    let fake = offered();
    fake.update(|s| {
        s.remote_commands.get_mut(&DESKTOP).unwrap()[0].description =
            "Fetch the nightly build.".into();
    });
    let h = ui_harness(fake);
    assert!(says(&h, "Fetch the nightly build."));
    h.get_by_label("From Desktop Swift Heron to this computer");
}

#[test]
fn the_projects_pull_button_works_through_it_too() {
    let fake = offered();
    let h = ui_harness(fake.clone());
    assert!(enabled(&h, "Pull from Desktop Swift Heron"));
    // It is no leave to send files there, and a sync may go either way.
    assert!(!enabled(&h, "Push to Desktop Swift Heron"));
    assert!(!enabled(&h, "Sync with Desktop Swift Heron"));

    // Without the offer, the missing permission stops the pull.
    fake.update(|s| s.remote_commands.clear());
    let h = ui_harness(fake.clone());
    assert!(!enabled(&h, "Pull from Desktop Swift Heron"));
}

#[test]
fn ticked_projects_are_pulled_together_when_each_one_has_it() {
    let fake = offered();
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Select").click();
    h.run();
    tick(&mut h, "garden-planner");
    assert!(enabled(&h, "Pull from Desktop Swift Heron"));
    assert!(!enabled(&h, "Push to Desktop Swift Heron"));
    h.get_by_role_and_label(Role::Button, "Pull from Desktop Swift Heron")
        .click();
    h.run();
    let asked = fake.actions();
    let [Action::PrepareBatch(req)] = &asked[..] else {
        panic!("expected one batch, got {asked:?}");
    };
    assert_eq!(
        (req.kind, &req.projects),
        (TransferKind::Pull, &vec![garden(&fake)])
    );

    // One the other computer doesn't let this one pull stands in the way.
    tick(&mut h, "seed-catalog");
    assert!(!enabled(&h, "Pull from Desktop Swift Heron"));
    assert!(says(
        &h,
        "Desktop Swift Heron lets this computer pull only garden-planner. Untick the others, \
         or allow pulls on Desktop Swift Heron."
    ));
}

#[test]
fn it_waits_while_another_transfer_is_open_or_its_computer_is_away() {
    let fake = offered();
    fake.update(|s| s.peers[0].online = false);
    let h = ui_harness(fake.clone());
    assert!(!enabled(&h, "Run Pull files"));
    fake.update(|s| {
        s.peers[0].online = true;
        s.transfer = TransferState::Preparing;
    });
    let h = ui_harness(fake.clone());
    assert!(!enabled(&h, "Run Pull files"));
}

/// A button that is off takes no keyboard, so a tooltip on it is out of
/// reach without a pointer.
#[test]
fn an_offer_that_cannot_start_says_why_in_words() {
    let fake = offered();
    fake.update(|s| {
        let push = offer(OPS, "ops", "push_files");
        s.remote_commands.insert(DESKTOP, vec![push]);
    });
    let mut h = ui_harness(fake.clone());
    h.get_by_label("1 remote command").click();
    h.run();
    assert!(!enabled(&h, "Run Pull files in ops"));
    assert!(says(
        &h,
        "Set up the matching project on this computer first."
    ));
    let fake = offered();
    fake.update(|s| s.peers[0].online = false);
    let mut h = ui_harness(fake.clone());
    assert!(says(&h, "Desktop Swift Heron is offline."));
    fake.update(|s| s.peers[0].online = true);
    h.run();
    assert!(!says(&h, "Desktop Swift Heron is offline."));
}

#[test]
fn files_of_a_project_that_is_not_here_yet_are_pulled_from_the_list() {
    let fake = offered();
    fake.update(|s| {
        s.remote_commands
            .insert(DESKTOP, vec![offer(OPS, "ops", "pull_files")]);
    });
    let mut h = ui_harness(fake.clone());
    assert!(
        h.query_by_role_and_label(Role::Button, "Run Pull files")
            .is_none()
    );
    h.get_by_label("1 remote command").click();
    h.run();
    // The list says of its other commands that they run there.
    assert!(says(
        &h,
        "Pull files copies a project's files and runs nothing there"
    ));
    // In the list, a row's name says its project.
    h.get_by_role_and_label(Role::Button, "Run Pull files in ops")
        .click();
    h.run();
    assert_eq!(fake.actions(), vec![pull_of(OPS)]);
    // The list gives way to the pull's own sheet.
    assert!(
        h.query_by_role_and_label(Role::Button, "Run Pull files in ops")
            .is_none()
    );
}

#[test]
fn a_built_in_command_this_version_does_not_know_waits_for_an_update() {
    let fake = offered();
    fake.update(|s| {
        let p = &s.projects[0];
        let c = offer(p.id, &p.name, "future_files");
        s.remote_commands.insert(DESKTOP, vec![c]);
    });
    let h = ui_harness(fake.clone());
    assert!(!enabled(&h, "Run Pull files"));
    assert!(says(
        &h,
        "Update Project Transfer on this computer to use it."
    ));
    // It is no leave to pull: only the command this version knows is.
    assert!(!enabled(&h, "Pull from Desktop Swift Heron"));
}

#[test]
fn the_ticked_computer_is_told_where_the_folders_are() {
    let fake = offered();
    let h = ui_harness(fake.clone());
    // One of garden-planner's folders has no place on the other computer,
    // which says so to a computer it lets pull.
    h.get_by_label("Not set up");
    assert!(h.query_by_label("Not shared with this computer").is_none());

    fake.update(|s| s.remote_commands.clear());
    let h = ui_harness(fake.clone());
    h.get_by_label("Not shared with this computer");
}

#[test]
fn a_pull_a_program_asked_for_shows_as_such() {
    let fake = offered();
    let project = garden(&fake);
    fake.update(|s| {
        s.transfer = TransferState::Preparing;
        s.by_program = Some(TransferRequest {
            peer: DESKTOP,
            project,
            direction: Direction::Pull,
            send_everything: false,
            only_chosen: false,
        });
    });
    let h = ui_harness(fake.clone());
    assert!(says(
        &h,
        "Scanning garden-planner here and on Desktop Swift Heron"
    ));
    assert!(says(&h, "A program on this computer asked for this pull"));
}

#[test]
fn a_push_offer_opens_a_push_preview_and_leaves_pulls_off() {
    let fake = offered();
    let project = garden(&fake);
    fake.update(|s| {
        let p = &s.projects[0];
        let mut c = offer(p.id, &p.name, "push_files");
        c.label = "Push files".into();
        s.remote_commands.insert(DESKTOP, vec![c]);
    });
    let mut h = ui_harness(fake.clone());
    assert!(!enabled(&h, "Pull from Desktop Swift Heron"));
    assert!(enabled(&h, "Push to Desktop Swift Heron"));
    h.get_by_label("Run Push files").click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::Prepare(TransferRequest {
            peer: DESKTOP,
            project,
            direction: Direction::Push,
            send_everything: false,
            only_chosen: false,
        })]
    );
}
