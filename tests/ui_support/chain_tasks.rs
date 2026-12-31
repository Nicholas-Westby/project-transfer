//! Chains with steps that the app does itself, for the window's tests and
//! screenshots: `Hand over` in garden-planner, which deploys the app and
//! sends its files to Desktop Swift Heron.

use super::chains::{BUILD, DEPLOY, RELEASE, TEST, add, command, offered_as, with_commands};
use super::proposals::{ONE, proposal, waits};
use super::remote::{DESKTOP, LAPTOP};
use crate::chain_support::{chain, group, on, step};
use project_transfer::chain::{BuiltIn, Chain, Task, When};
use project_transfer::core::{CommandRun, OutputLine, RunClock, RunStatus, UiState};
use project_transfer::model::InstanceId;
use project_transfer::proposals::{NewChain, Runs, What};
use std::time::Duration;

/// `task` with Desktop Swift Heron.
pub fn desktop(task: Task) -> BuiltIn {
    BuiltIn::with(task, DESKTOP, "Desktop Swift Heron")
}

/// It tests and deploys, looks whether the other copy is behind, sends the
/// files if it is, and makes a backup.
pub fn hand_over() -> Chain {
    let mut push = desktop(Task::PushFiles);
    push.over = true;
    chain([
        on(When::Always, step(TEST)),
        step(DEPLOY),
        group(
            "Send it",
            [
                on(When::Always, step(desktop(Task::TransferStatus))),
                on(When::AnyFailed, step(push)),
            ],
        ),
        // The seed's laptop lets this computer push nothing.
        step(BuiltIn::with(Task::PushFiles, LAPTOP, "Laptop Quiet Finch")),
        step(BuiltIn::alone(Task::Backup)),
    ])
}

/// `Hand over` in garden-planner, which `computers` may run too.
pub fn with_hand_over(s: &mut UiState, computers: &[InstanceId]) {
    with_commands(s);
    let mut c = command(RELEASE, "Hand over", "");
    c.description = "Deploys the app and brings the others up to date.".into();
    add(&mut s.projects, c, hand_over(), computers);
}

/// Desktop Swift Heron runs `Hand over` for this computer.
pub fn offered(s: &mut UiState) {
    let mut there = s.clone();
    with_hand_over(&mut there, &[]);
    let chain = offered_as(&there.projects, &there.projects[0].commands[0]);
    s.remote_commands.insert(DESKTOP, vec![chain]);
}

/// It is at the push, whose approval it waits for.
pub fn under_way(s: &mut UiState) {
    with_hand_over(s, &[]);
    let said = |text: &str| OutputLine::new(false, text);
    let lines = [
        "1 Test",
        "Test passed in 12s30ms.",
        "2 Deploy",
        "Deploy passed in 41s309ms.",
        "Group 3, Send it",
        "3.1 Transfer status with Desktop Swift Heron",
        "Changed since the last transfer between them: 4 files on this computer, and nothing on \
         Desktop Swift Heron.",
        "Transfer status with Desktop Swift Heron failed after 210ms.",
        "3.2 Push files to Desktop Swift Heron",
    ];
    let run = CommandRun {
        id: uuid::Uuid::from_u128(77),
        lines: lines.map(said).into(),
        status: RunStatus::Running,
        input: None,
        asked_by: None,
        by_program: false,
        waiting: false,
        gated: false,
        sending: None,
        at: Some("Waiting for approval on Desktop Swift Heron".into()),
        state: None,
        clock: RunClock::at(Duration::from_millis(53_800)),
    };
    s.command_runs.insert(RELEASE, run);
}

/// Desktop Swift Heron proposes a chain that ends by sending it the files.
pub fn proposed(s: &mut UiState) {
    with_commands(s);
    let mut push = desktop(Task::PushFiles);
    push.over = true;
    let new = What::NewChain(NewChain {
        label: "Build and send".into(),
        description: "Builds the app and pushes it to Desktop Swift Heron.".into(),
        steps: chain([
            on(When::Always, step(Runs::Command(BUILD))),
            step(Runs::BuiltIn(push)),
        ]),
    });
    let new = waits(
        new,
        "I test each build here, and asked for the files each time.",
    );
    s.proposals.push(proposal(ONE, vec![new]));
}
