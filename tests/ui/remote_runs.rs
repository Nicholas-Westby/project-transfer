//! Remote runs through the window of the computer that keeps the command:
//! its editor says which paired computers may run it here, and its row and
//! output say who that is.

use super::chains::click;
use crate::ui_support::remote::{self, DEPS, DESKTOP, LAPTOP};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, CommandRun, RunClock, RunStatus};
use project_transfer::model::Command;
use project_transfer::ui::{App, Backend};
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

fn garden(fake: &FakeBackend) -> Uuid {
    fake.snapshot().projects[0].id
}

fn deps(fake: &FakeBackend) -> Command {
    let s = fake.snapshot();
    let found = s.projects[0].commands.iter().find(|c| c.id == DEPS);
    found.unwrap().clone()
}

/// The seed with Fetch dependencies running for `computers`.
fn kept_for(computers: &[Uuid]) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| remote::kept_for(s, computers));
    fake
}

/// Opens the editor of Fetch dependencies, the second command.
fn open_editor(h: &mut Harness<'static, App>) {
    h.get_by_role_and_label(Role::Button, "Edit Fetch dependencies")
        .click();
    h.run();
    h.get_by_label("Edit command");
}

/// Scrolls to it first, as its user does where the sheet is long.
fn tick(h: &mut Harness<'static, App>, name: &str) {
    h.get_by_role_and_label(Role::CheckBox, name).scroll_to_me();
    h.run();
    h.get_by_role_and_label(Role::CheckBox, name).click();
    h.run();
}

fn ticked(h: &Harness<'static, App>, name: &str) -> bool {
    let b = h.get_by_role_and_label(Role::CheckBox, name);
    b.accesskit_node().toggled() == Some(Toggled::True)
}

fn save(h: &mut Harness<'static, App>) {
    h.get_by_role_and_label(Role::Button, "Save command")
        .click();
    h.run();
}

fn edit_of(fake: &FakeBackend) -> Action {
    Action::EditCommand(garden(fake), DEPS, deps(fake).text())
}

#[test]
fn the_editor_lets_a_paired_computer_run_the_command() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    open_editor(&mut h);
    h.get_by_label("Remote runs");
    assert!(!ticked(&h, "Desktop Swift Heron"));
    assert!(!ticked(&h, "Laptop Quiet Finch"));
    tick(&mut h, "Desktop Swift Heron");
    save(&mut h);
    assert_eq!(
        fake.actions(),
        vec![Action::EditRemote(
            garden(&fake),
            DEPS,
            deps(&fake).text(),
            vec![DESKTOP],
            false
        )]
    );
}

/// Where a command runs is said over the boxes: a click on a ticked
/// computer runs it here, not there.
#[test]
fn the_editor_says_where_a_command_another_computer_can_run_runs() {
    const HERE_ONLY: &str = "only on the computer where you run it";
    const FOR_OTHERS: &str = "on this computer, also when a computer ticked for it asks";
    let says = |h: &Harness<'static, App>, part: &str| {
        h.query_all_by_role(Role::Label)
            .any(|n| n.accesskit_node().value().is_some_and(|v| v.contains(part)))
    };
    let mut h = ui_harness(FakeBackend::seeded());
    open_editor(&mut h);
    assert!(says(&h, HERE_ONLY) && !says(&h, FOR_OTHERS));
    tick(&mut h, "Desktop Swift Heron");
    assert!(says(&h, FOR_OTHERS) && !says(&h, HERE_ONLY));
}

#[test]
fn saving_with_the_same_computers_ticked_changes_nothing_about_them() {
    let fake = kept_for(&[LAPTOP]);
    let mut h = ui_harness(fake.clone());
    open_editor(&mut h);
    assert!(ticked(&h, "Laptop Quiet Finch"));
    assert!(!ticked(&h, "Desktop Swift Heron"));
    save(&mut h);
    assert_eq!(fake.actions(), vec![edit_of(&fake)]);
}

const KEEP: &str = "Keep it on this computer";

#[test]
fn unticking_every_computer_stops_the_remote_runs_and_keeps_the_command_here() {
    let fake = kept_for(&[DESKTOP, LAPTOP]);
    let mut h = ui_harness(fake.clone());
    open_editor(&mut h);
    // While a computer runs it, staying here is not a choice.
    assert!(h.query_by_role_and_label(Role::CheckBox, KEEP).is_none());
    tick(&mut h, "Desktop Swift Heron");
    tick(&mut h, "Laptop Quiet Finch");
    assert!(ticked(&h, KEEP));
    h.get_by_label_contains("No computer runs it now. It still stays on this computer");
    save(&mut h);
    assert_eq!(
        fake.actions(),
        vec![Action::EditRemote(
            garden(&fake),
            DEPS,
            deps(&fake).text(),
            vec![],
            false
        )]
    );
}

#[test]
fn a_command_no_computer_runs_travels_again_only_when_its_user_says_so() {
    let fake = kept_for(&[]);
    let mut h = ui_harness(fake.clone());
    open_editor(&mut h);
    assert!(ticked(&h, KEEP));
    let share = h.get_by_role_and_label(Role::CheckBox, "Share with other projects");
    assert!(!share.accesskit_node().is_disabled());
    save(&mut h);
    assert_eq!(fake.actions(), vec![edit_of(&fake)]);

    open_editor(&mut h);
    tick(&mut h, KEEP);
    h.get_by_label_contains("it travels with its project again");
    let share = h.get_by_role_and_label(Role::CheckBox, "Share with other projects");
    assert!(!share.accesskit_node().is_disabled());
    save(&mut h);
    assert_eq!(
        fake.actions()[1..],
        [
            edit_of(&fake),
            Action::LetCommandTravel(garden(&fake), DEPS)
        ]
    );
}

#[test]
fn a_command_that_never_ran_for_anyone_is_not_asked_whether_to_stay() {
    let mut h = ui_harness(FakeBackend::seeded());
    open_editor(&mut h);
    assert!(h.query_by_role_and_label(Role::CheckBox, KEEP).is_none());
    tick(&mut h, "Desktop Swift Heron");
    tick(&mut h, "Desktop Swift Heron");
    assert!(h.query_by_role_and_label(Role::CheckBox, KEEP).is_none());
}

#[test]
fn sharing_and_remote_permissions_can_be_selected_together() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    open_editor(&mut h);
    tick(&mut h, "Desktop Swift Heron");
    tick(&mut h, "Share with other projects");
    h.get_by_label_contains("pauses remote runs");
    save(&mut h);
    assert_eq!(
        fake.actions(),
        vec![
            Action::EditRemote(
                garden(&fake),
                DEPS,
                deps(&fake).text(),
                vec![DESKTOP],
                false
            ),
            Action::ShareCommand(garden(&fake), DEPS)
        ]
    );
}

#[test]
fn linked_commands_have_their_own_remote_permissions() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let c = &mut s.projects[0].commands[1];
        c.linked_to = Some(Uuid::from_u128(40));
    });
    let mut h = ui_harness(fake);
    open_editor(&mut h);
    h.get_by_label("Remote runs");
    h.get_by_label_contains("pauses remote runs");
    tick(&mut h, "Desktop Swift Heron");
}

#[test]
fn with_no_paired_computer_the_editor_says_to_pair_one() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.peers.clear();
        s.selected_peer = None;
    });
    let mut h = ui_harness(fake);
    open_editor(&mut h);
    h.get_by_label("Pair a computer to let it run this command here.");
}

#[test]
fn a_new_command_can_run_for_a_computer_from_the_start() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Add command").click();
    h.run();
    for (field, text) in [("Label", "API token"), ("Command", "./token.sh")] {
        let f = h.get_by_role_and_label(Role::TextInput, field);
        f.focus();
        f.type_text(text);
        h.run();
    }
    tick(&mut h, "Laptop Quiet Finch");
    h.get_all_by_role_and_label(Role::Button, "Add command")
        .last()
        .unwrap()
        .click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::AddCommandFor(
            garden(&fake),
            CommandText::new("API token", "./token.sh"),
            vec![LAPTOP],
            false,
        )]
    );
}

#[test]
fn a_kept_command_says_who_it_runs_for() {
    let h = ui_harness(kept_for(&[LAPTOP]));
    h.get_by_label("Runs for Laptop Quiet Finch, Fetch dependencies");
    let h = ui_harness(kept_for(&[DESKTOP, LAPTOP]));
    h.get_by_label("Runs for 2 computers, Fetch dependencies");
    let h = ui_harness(FakeBackend::seeded());
    assert!(h.query_by_label_contains("Runs for").is_none());
    assert!(
        h.query_by_label_contains("Stays on this computer")
            .is_none()
    );
}

#[test]
fn a_kept_command_no_computer_runs_says_that_it_stays() {
    let h = ui_harness(kept_for(&[]));
    h.get_by_label("Stays on this computer, Fetch dependencies");
    assert!(h.query_by_label_contains("Runs for").is_none());
    // Nor does it count one that is no longer paired.
    let h = ui_harness(kept_for(&[Uuid::from_u128(4242)]));
    h.get_by_label("Stays on this computer, Fetch dependencies");
    assert!(h.query_by_label_contains("Runs for").is_none());
}

#[test]
fn a_kept_command_whose_text_changed_some_other_way_says_it_is_paused() {
    let fake = kept_for(&[LAPTOP]);
    fake.update(|s| s.projects[0].commands[1].line = "make deps --force".into());
    let h = ui_harness(fake);
    h.get_by_label("Remote runs paused, Fetch dependencies");
    assert!(h.query_by_label_contains("Runs for").is_none());
}

#[test]
fn the_output_says_which_computer_asked_for_a_run() {
    let fake = kept_for(&[LAPTOP]);
    let asked = |status, millis| CommandRun {
        id: uuid::Uuid::new_v4(),
        lines: vec![],
        status,
        input: None,
        asked_by: Some("Laptop Quiet Finch".into()),
        by_program: false,
        waiting: false,
        gated: false,
        sending: None,
        at: None,
        clock: RunClock::at(Duration::from_millis(millis)),
        state: None,
    };
    fake.update(|s| {
        s.command_runs
            .insert(DEPS, asked(RunStatus::Running, 65_900));
    });
    let mut h = ui_harness(fake.clone());
    let row = "Output of Fetch dependencies";
    click(&mut h, &format!("Running for Laptop Quiet Finch… {row}"));
    h.get_by_label("Running for Laptop Quiet Finch · 1m5s…");
    fake.update(|s| {
        s.command_runs
            .insert(DEPS, asked(RunStatus::Exited(Some(0)), 325_400));
    });
    h.run_ok();
    h.get_by_label(&format!("Finished for Laptop Quiet Finch. {row}"));
    h.get_by_label("Finished with exit code 0 in 5m25s400ms · asked by Laptop Quiet Finch");
}

#[test]
fn the_gate_is_saved_with_the_grant_and_first_enter_cannot_approve() {
    let fake = FakeBackend::seeded();
    let mut h = super::proposals_race::timed(&fake);
    h.run_ok();
    open_editor(&mut h);
    tick(&mut h, "Desktop Swift Heron");
    tick(&mut h, "Require approval for every remote run");
    save(&mut h);
    assert_eq!(
        fake.actions(),
        [Action::EditRemote(
            garden(&fake),
            DEPS,
            deps(&fake).text(),
            vec![DESKTOP],
            true
        )]
    );
    fake.update(|s| {
        let p = &s.projects[0];
        let ask = project_transfer::core::Approval::new(DESKTOP, "Desktop", p, &p.commands[1]);
        s.approvals.push(ask.into());
    });
    h.run_steps(5);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(
        h.get_by_label("Approve once")
            .accesskit_node()
            .is_disabled()
    );
    assert_eq!(fake.actions().len(), 1);
    h.get_by_label("Deny").click();
    h.run_steps(2);
    assert!(matches!(
        fake.actions().last(),
        Some(Action::AnswerRun(_, false))
    ));
}

#[path = "remote_runs_saved.rs"]
mod saved;
