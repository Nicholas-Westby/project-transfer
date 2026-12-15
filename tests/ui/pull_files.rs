//! Pull files, the built-in command, on the computer that keeps a
//! project's files: its user adds it, says who may pull, and sees on its
//! row what that lets them do.

use crate::ui_support::remote::{self, DESKTOP, LAPTOP, PULLS};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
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

fn ticked(h: &Harness<'static, App>, name: &str) -> bool {
    let b = h.get_by_role_and_label(Role::CheckBox, name);
    b.accesskit_node().toggled() == Some(Toggled::True)
}

fn enabled(h: &Harness<'static, App>, button: &str) -> bool {
    let b = h.get_by_role_and_label(Role::Button, button);
    !b.accesskit_node().is_disabled()
}

fn says(h: &Harness<'static, App>, part: &str) -> bool {
    h.query_all_by_role(Role::Label)
        .any(|n| n.accesskit_node().value().is_some_and(|v| v.contains(part)))
}

/// The seed, whose garden-planner lets `computers` pull its files.
fn kept_for(computers: &[Uuid]) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| remote::lets_pull(s, computers));
    fake
}

#[test]
fn the_add_sheet_lets_ticked_computers_pull_the_projects_files() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_role_and_label(Role::Button, "Add command").click();
    h.run();
    h.get_by_label("Built-in commands").click();
    h.run();
    h.get_by_label("Pull files");
    assert!(says(&h, "runs nothing on this computer"));
    assert!(!enabled(&h, "Add Pull files"), "nobody is ticked yet");
    assert!(!says(&h, "every file in this project's folders"));
    tick(&mut h, "Desktop Swift Heron");
    // What a ticked computer gets is said before it is given.
    assert!(says(&h, "every file in this project's folders"));
    assert!(says(&h, "the ignore list leaves out"));
    h.get_by_role_and_label(Role::Button, "Add Pull files")
        .click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::ConfigureFiles(
            garden(&fake),
            false,
            project_transfer::core::FileGrant {
                computers: vec![DESKTOP],
                ..Default::default()
            }
        )]
    );
    assert!(
        h.query_by_role_and_label(Role::Button, "Add Pull files")
            .is_none(),
        "the sheet closed"
    );
}

#[test]
fn a_project_has_it_once() {
    let fake = kept_for(&[DESKTOP]);
    let mut h = ui_harness(fake.clone());
    h.get_by_role_and_label(Role::Button, "Add command").click();
    h.run();
    h.get_by_label("Built-in commands").click();
    h.run();
    assert!(says(&h, "has Pull files already"));
    assert!(!enabled(&h, "Add Pull files"));
    assert!(
        h.query_by_role_and_label(Role::CheckBox, "Desktop Swift Heron")
            .is_none()
    );
}

#[test]
fn its_row_says_who_may_pull_and_runs_nothing() {
    let fake = kept_for(&[DESKTOP]);
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Pull files");
    h.get_by_label("Built in");
    h.get_by_label("Desktop Swift Heron may pull");
    assert!(says(&h, "Lets it copy this project's files"));
    assert!(
        h.query_by_role_and_label(Role::Button, "Run Pull files")
            .is_none()
    );
    let two = ui_harness(kept_for(&[DESKTOP, LAPTOP]));
    two.get_by_label("2 computers may pull");
    assert!(says(&two, "Lets them copy this project's files"));

    // Its Edit says who may pull, and nothing else.
    let edits: Vec<_> = h
        .get_all_by_role_and_label(Role::Button, "Edit Pull files")
        .collect();
    edits.last().unwrap().click();
    h.run();
    assert!(ticked(&h, "Desktop Swift Heron"));
    assert!(!ticked(&h, "Laptop Quiet Finch"));
    assert!(
        h.query_by_role_and_label(Role::TextInput, "Command")
            .is_none()
    );
    tick(&mut h, "Laptop Quiet Finch");
    tick(&mut h, "Desktop Swift Heron");
    h.get_by_role_and_label(Role::Button, "Save who may pull")
        .click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::ConfigureFiles(
            garden(&fake),
            false,
            project_transfer::core::FileGrant {
                computers: vec![LAPTOP],
                ..Default::default()
            }
        )]
    );
}

#[test]
fn with_nobody_ticked_its_row_says_so_and_deleting_it_says_what_ends() {
    let fake = kept_for(&[]);
    let mut h = ui_harness(fake.clone());
    h.get_by_label("No computer may pull");
    assert!(says(&h, "Tick a computer in Edit"));
    assert!(!says(&h, "Lets them copy"));
    let deletes: Vec<_> = h
        .get_all_by_role_and_label(Role::Button, "Delete Pull files")
        .collect();
    deletes.last().unwrap().click();
    h.run();
    h.get_by_label("Delete Pull files?");
    assert!(says(&h, "can no longer pull this project's files"));
    h.get_by_role_and_label(Role::Button, "Delete command")
        .click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::DeleteCommand(garden(&fake), PULLS)]
    );
}

#[test]
fn switching_to_push_never_carries_over_read_permission() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    for label in ["Add command", "Built-in commands"] {
        h.get_by_label(label).click();
        h.run();
    }
    tick(&mut h, "Desktop Swift Heron");
    h.get_by_label("Push files").click();
    h.run();
    assert!(!enabled(&h, "Add Push files"));
    assert!(!ticked(&h, "Desktop Swift Heron"));
    tick(&mut h, "Laptop Quiet Finch");
    assert!(says(&h, "replace or delete any file"));
    h.get_by_label("Add Push files").click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::ConfigureFiles(
            garden(&fake),
            true,
            project_transfer::core::FileGrant {
                computers: vec![LAPTOP],
                ..Default::default()
            }
        )]
    );
}
