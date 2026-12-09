//! A computer that may push changes the files a command uses. Where this
//! computer's user lets one run commands here, or lets one push, the
//! window says what the two mean together.

mod ui_support;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::ui::App;
use ui_support::remote::{self, DESKTOP, LAPTOP};
use ui_support::{FakeBackend, ui_harness};

const ONE: &str = "Desktop Swift Heron may push to this computer, so it can change this \
    project's files and, through them, what this command does. To rule that out, turn off its \
    pushes under Manage paired computers.";

const BOTH: &str = "Desktop Swift Heron and Laptop Quiet Finch may push to this computer, so \
    they can change this project's files and, through them, what this command does. To rule \
    that out, turn off their pushes under Manage paired computers.";

/// Opens the editor of Fetch dependencies, the second command.
fn open_editor(h: &mut Harness<'static, App>) {
    h.get_all_by_role_and_label(Role::Button, "Edit")
        .nth(1)
        .unwrap()
        .click();
    h.run();
    h.get_by_label("Edit command");
}

fn tick(h: &mut Harness<'static, App>, name: &str) {
    h.get_by_role_and_label(Role::CheckBox, name).click();
    h.run();
}

#[test]
fn ticking_a_computer_that_may_push_says_what_that_lets_it_do() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    open_editor(&mut h);
    assert!(h.query_by_label_contains("may push to this").is_none());
    tick(&mut h, "Desktop Swift Heron");
    h.get_by_label(ONE);
    tick(&mut h, "Laptop Quiet Finch");
    h.get_by_label(BOTH);
    tick(&mut h, "Laptop Quiet Finch");
    tick(&mut h, "Desktop Swift Heron");
    assert!(h.query_by_label_contains("may push to this").is_none());
}

#[test]
fn a_ticked_computer_that_may_not_push_needs_no_caution() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.peers[0].peer.allows.may_push_to_me = false;
        // Pulling reads files and changes none.
        s.peers[0].peer.allows.may_pull_from_me = true;
    });
    let mut h = ui_harness(fake.clone());
    open_editor(&mut h);
    tick(&mut h, "Desktop Swift Heron");
    assert!(h.query_by_label_contains("may push to this").is_none());
    // Only the ones that may push are named.
    tick(&mut h, "Laptop Quiet Finch");
    h.get_by_label_contains("Laptop Quiet Finch may push to this computer, so it can");
}

#[test]
fn letting_a_computer_push_says_so_when_it_runs_commands_here() {
    let one = "It runs 1 command on this computer. Because it may push, it can change the \
               files that command uses and, through them, what it does.";
    let fake = FakeBackend::seeded();
    fake.update(|s| remote::kept_for(s, &[DESKTOP]));
    let mut h = ui_harness(fake.clone());
    ui_support::open_computers(&mut h);
    // Said once: for the computer that runs a command, not the other.
    assert_eq!(h.query_all_by_label(one).count(), 1);

    fake.update(|s| s.peers[0].peer.allows.may_push_to_me = false);
    h.run();
    assert!(h.query_by_label_contains("Because it may push").is_none());

    fake.update(|s| {
        s.peers[1].peer.allows.may_push_to_me = true;
        remote::kept_for(s, &[LAPTOP]);
        remote::kept_too(s, &[LAPTOP]);
    });
    h.run();
    h.get_by_label(
        "It runs 2 commands on this computer. Because it may push, it can change the files \
         those commands use and, through them, what they do.",
    );
}
