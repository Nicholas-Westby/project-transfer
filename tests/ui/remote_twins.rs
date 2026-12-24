//! A transfer can bring a command into a second project under the id it has
//! in the first. In a computer's list each of the two is its own.

use super::chains::{click, enter};
use super::compact::{H, is_open, window};
use crate::ui_support::remote::{self, DESKTOP, OPS};
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, UiState};
use project_transfer::model::CommandView;

const HERE: &str = "API token in garden-planner";
const TWIN: &str = "API token in ops";

/// Desktop Swift Heron offers `API token` in garden-planner and, with a
/// text of its own, in ops.
fn twins(s: &mut UiState) {
    remote::offered(s, "./token.sh \"$INPUT_ENVIRONMENT\"");
    let all = s.remote_commands.get_mut(&DESKTOP).unwrap();
    let mut twin = all[0].clone();
    (twin.project, twin.project_name) = (OPS, "ops".into());
    twin.line = "./ops-token.sh \"$INPUT_ENVIRONMENT\"".into();
    all.push(twin);
}

fn open(h: &H) -> [bool; 2] {
    [HERE, TWIN].map(|name| is_open(h, name))
}

#[test]
fn each_name_in_the_compact_list_opens_its_own_row() {
    let (_, mut h) = window(|s| {
        twins(s);
        s.me.command_view = CommandView::Compact;
    });
    click(&mut h, "3 remote commands");
    assert_eq!(open(&h), [false, false]);
    click(&mut h, HERE);
    assert_eq!(open(&h), [true, false]);
    click(&mut h, TWIN);
    assert_eq!(open(&h), [true, true]);
    click(&mut h, HERE);
    assert_eq!(open(&h), [false, true]);
}

#[test]
fn run_asks_for_the_values_of_the_command_in_its_own_project() {
    let (fake, mut h) = window(twins);
    click(&mut h, "3 remote commands");
    click(&mut h, "Run API token in ops");
    h.get_by_label("./ops-token.sh \"$INPUT_ENVIRONMENT\"");
    enter(&mut h, "Environment", "staging");
    click(&mut h, "Run API token");
    let ran = fake.actions();
    let [Action::RunRemote { run, .. }] = &ran[..] else {
        panic!("{ran:?}")
    };
    assert_eq!(run.project, OPS);
}

#[test]
fn live_output_and_stop_belong_to_the_project_that_ran() {
    use project_transfer::core::{CommandRun, OutputLine};

    let (fake, mut h) = window(|s| {
        twins(s);
        let mut run = CommandRun::started(None);
        run.push(OutputLine::new(false, "Only in ops"));
        s.remote_runs.insert((DESKTOP, OPS, remote::TOKEN), run);
    });
    assert!(h.query_by_label("Only in ops").is_none());
    assert!(h.query_by_label("Stop API token").is_none());
    click(&mut h, "3 remote commands");
    h.get_by_label("Only in ops");
    assert!(
        h.query_by_label("Stop API token in garden-planner")
            .is_none()
    );
    click(&mut h, "Stop API token in ops");
    assert_eq!(
        fake.actions(),
        [Action::StopRemote(DESKTOP, OPS, remote::TOKEN)]
    );
}
