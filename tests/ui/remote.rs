//! Remote commands through the window of the computer that asks: they show
//! under their project and in the selected computer's list, run there, and
//! can't be changed here.

use crate::ui_support::remote::{self, DESKTOP, LOGS, OPS, TOKEN};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, RunStatus};
use project_transfer::protocol::RunOf;
use project_transfer::ui::{App, Backend};
use std::sync::Arc;
use uuid::Uuid;

/// The seed with what Desktop Swift Heron runs for this computer: `API
/// token` in garden-planner, which is here too, and `Tail logs` in a
/// project that isn't.
fn offered(token_line: &str) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| remote::offered(s, token_line));
    fake
}

fn garden(fake: &FakeBackend) -> Uuid {
    fake.snapshot().projects[0].id
}

fn count(h: &Harness<'static, App>, label: &str) -> usize {
    h.query_all_by_role_and_label(Role::Button, label).count()
}

fn type_into(h: &mut Harness<'static, App>, field: &str, text: &str) {
    let f = h.get_by_role_and_label(Role::TextInput, field);
    f.focus();
    f.type_text(text);
    h.run();
}

fn run_token(fake: &FakeBackend, inputs: &[(&str, &str)]) -> Action {
    Action::RunRemote {
        peer: DESKTOP,
        run: RunOf {
            project: garden(fake),
            command: TOKEN,
            chain: None,
            inputs: inputs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        },
        files: vec![],
    }
}

#[test]
fn a_remote_command_shows_under_its_project_and_runs_on_the_other_computer() {
    let fake = offered("./token.sh");
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Runs on Desktop Swift Heron, API token");
    h.get_by_label("./token.sh");
    h.get_by_label("Prints a token for the staging API.");
    // The one from a project that isn't here stays out of this project.
    assert!(h.query_by_label("Run Tail logs").is_none());
    h.get_by_label("Run API token").click();
    h.run();
    assert_eq!(fake.actions(), vec![run_token(&fake, &[])]);
}

/// A project made on each computer on its own has another id on each,
/// until a transfer joins the two. What the other computer runs in its
/// one still belongs under this computer's.
#[test]
fn a_remote_command_shows_under_the_project_of_the_same_name_made_here() {
    let fake = offered("./token.sh");
    let theirs = Uuid::from_u128(77);
    fake.update(|s| {
        let name = format!(" {}", s.projects[0].name.to_uppercase());
        let all = s.remote_commands.get_mut(&DESKTOP).unwrap();
        (all[0].project, all[0].project_name) = (theirs, name);
    });
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Run API token").click();
    h.run();
    // By the id the other computer knows its project by.
    let ran = fake.actions();
    let Some(Action::RunRemote { run, .. }) = ran.first() else {
        panic!("{ran:?}")
    };
    assert_eq!(run.project, theirs);

    // Not once the name could mean either of two projects here.
    fake.update(|s| {
        let mut twin = s.projects[0].clone();
        twin.id = Uuid::from_u128(78);
        s.projects.push(twin);
    });
    h.run();
    assert!(h.query_by_label("Run API token").is_none());
}

#[test]
fn a_remote_command_cannot_be_edited_or_deleted_here() {
    let plain = FakeBackend::seeded();
    let h = ui_harness(plain);
    let (edit, delete) = (count(&h, "Edit"), count(&h, "Delete"));
    let h = ui_harness(offered("./token.sh"));
    h.get_by_label("Run API token");
    assert_eq!((count(&h, "Edit"), count(&h, "Delete")), (edit, delete));
}

#[test]
fn a_remote_command_asks_for_its_inputs_before_it_runs() {
    let fake = offered("./token.sh \"$INPUT_ENVIRONMENT\"");
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Run API token").click();
    h.run();
    assert_eq!(fake.actions(), vec![], "nothing runs before the values");
    h.get_by_label("Run API token on Desktop Swift Heron");
    type_into(&mut h, "Environment", "staging");
    // The dialog's, made after the row's of the same name behind it.
    let run = h.get_all_by_role_and_label(Role::Button, "Run API token");
    run.last().unwrap().click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![run_token(&fake, &[("INPUT_ENVIRONMENT", "staging")])]
    );
    assert!(
        h.query_by_label("Run API token on Desktop Swift Heron")
            .is_none()
    );
}

#[test]
fn a_running_remote_command_shows_what_it_prints_and_can_be_stopped() {
    let fake = offered("./token.sh");
    fake.update(|s| remote::token_run(s, &["fetching a token"], RunStatus::Running));
    let mut h = ui_harness(fake.clone());
    h.get_by_label("fetching a token");
    h.get_by_label("Running on Desktop Swift Heron · 3s…");
    let start = h.get_by_label("Run API token");
    assert!(start.accesskit_node().is_disabled(), "one run at a time");
    // The seeded local command is running too, so this is the last Stop.
    h.get_by_role_and_label(Role::Button, "Stop API token")
        .click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::StopRemote(DESKTOP, garden(&fake), TOKEN)]
    );
}

#[test]
fn a_computer_that_is_offline_runs_nothing() {
    let fake = offered("./token.sh");
    fake.update(|s| s.peers[0].online = false);
    let mut h = ui_harness(fake.clone());
    let start = h.get_by_label("Run API token");
    assert!(start.accesskit_node().is_disabled());
    start.click();
    h.run();
    assert_eq!(fake.actions(), vec![]);
}

#[test]
fn the_selected_computers_remote_commands_open_from_the_top_of_the_window() {
    let fake = offered("./token.sh");
    let mut h = ui_harness(fake.clone());
    h.get_by_label("2 remote commands").click();
    h.run();
    h.get_by_label("Commands on Desktop Swift Heron");
    // By project, with the one whose project isn't on this computer.
    h.get_by_label("ops");
    // In the list, a row's name says its project.
    h.get_by_label("Run Tail logs in ops").click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::RunRemote {
            peer: DESKTOP,
            run: RunOf {
                project: OPS,
                command: LOGS,
                chain: None,
                inputs: vec![],
            },
            files: vec![],
        }]
    );
    // The list stays open, so what the command prints can be read there.
    h.get_by_label("Commands on Desktop Swift Heron");
    h.get_by_role_and_label(Role::Button, "Close").click();
    h.run();
    assert!(
        h.query_by_label("Commands on Desktop Swift Heron")
            .is_none()
    );
}

#[test]
fn a_run_from_the_list_returns_to_it_after_asking_for_values() {
    let fake = offered("./token.sh \"$INPUT_ENVIRONMENT\"");
    let mut h = ui_harness(fake.clone());
    h.get_by_label("2 remote commands").click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Run API token in garden-planner")
        .click();
    h.run();
    h.get_by_label("Run API token on Desktop Swift Heron");
    type_into(&mut h, "Environment", "staging");
    // The dialog's, made after the row's of the same name behind it.
    let run = h.get_all_by_role_and_label(Role::Button, "Run API token");
    run.last().unwrap().click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![run_token(&fake, &[("INPUT_ENVIRONMENT", "staging")])]
    );
    h.get_by_label("Commands on Desktop Swift Heron");
}

#[test]
fn a_computer_that_runs_nothing_for_this_one_has_no_list() {
    let fake = FakeBackend::seeded();
    let h = ui_harness(fake.clone());
    assert!(h.query_by_label_contains("remote command").is_none());
    // One command reads as one.
    let fake = offered("./token.sh");
    fake.update(|s| s.remote_commands.get_mut(&DESKTOP).unwrap().truncate(1));
    let h = ui_harness(fake);
    h.get_by_label("1 remote command");
}

/// The smallest window, where the top bar is at its most crowded.
fn smallest(fake: Arc<FakeBackend>) -> Harness<'static, App> {
    let mut h = crate::ui_support::build(
        fake,
        Box::new(crate::ui_support::NoPicker),
        crate::ui_support::SMALLEST,
        1.0,
        false,
    );
    h.run();
    h
}

#[test]
fn a_crowded_top_bar_keeps_the_list_in_the_computers_menu() {
    let fake = offered("./token.sh");
    fake.update(|s| {
        s.peers[0].online = false;
        s.peers[0].last_seen_ms = Some(crate::ui_support::seed::now_ms() - 3 * 3_600_000);
    });
    let mut h = smallest(fake);
    h.get_by_label("Offline, last seen 3 hours ago");
    assert!(h.query_by_label("2 remote commands").is_none());
    h.get_by_label("Desktop Swift Heron, choose a computer")
        .click();
    h.run();
    h.get_by_label("Remote commands on Desktop Swift Heron…")
        .click();
    h.run();
    h.get_by_label("Commands on Desktop Swift Heron");
}

#[test]
fn the_link_leaves_an_update_its_whole_button() {
    use project_transfer::core::UpdateState;
    let fake = offered("./token.sh");
    fake.update(|s| s.update = UpdateState::Available("0.1.95".into()));
    let h = smallest(fake.clone());
    let update = h.get_by_label("Update to v0.1.95").rect();
    if let Some(link) = h.query_by_label("2 remote commands") {
        assert!(link.rect().right() < update.left(), "they overlap");
    }
    // With nothing else to make room for, the link is there.
    fake.update(|s| s.update = UpdateState::Off);
    let h = smallest(fake);
    let link = h.get_by_label("2 remote commands").rect();
    let version = concat!("v", env!("CARGO_PKG_VERSION"));
    assert!(link.right() < h.get_by_label(version).rect().left());
}

#[test]
fn the_list_of_a_computers_commands_does_not_repeat_its_name_on_each() {
    let mut h = ui_harness(offered("./token.sh"));
    h.get_by_label("Runs on Desktop Swift Heron, API token");
    h.get_by_label("2 remote commands").click();
    h.run();
    // Still only the one on the project's row behind the list.
    assert_eq!(
        h.query_all_by_label_contains("Runs on Desktop Swift Heron")
            .count(),
        1
    );
}
