//! A project that has a Continuous push to Desktop Swift Heron and a
//! Continuous pull from Laptop Quiet Finch, and what the window shows of
//! the ones that are on.

use super::FakeBackend;
use super::remote::{DESKTOP, LAPTOP};
use project_transfer::core::{CommandRun, OnNow, Ongoing, OutputLine, RunClock, UiState};
use project_transfer::model::Direction;
use project_transfer::remote_commands::{Continuous, Stops};
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

pub const PUSH: Uuid = Uuid::from_u128(101);
pub const PULL: Uuid = Uuid::from_u128(102);

/// garden-planner has both commands.
pub fn kept(s: &mut UiState) {
    let all = [
        (PUSH, Direction::Push, DESKTOP),
        (PULL, Direction::Pull, LAPTOP),
    ];
    for (id, direction, with) in all {
        let set = Continuous {
            direction,
            with: Some(with),
            stops: Stops::default(),
        };
        let mut c = set.command(5);
        c.id = id;
        s.projects[0].commands.push(c);
    }
}

/// The push of garden-planner that is on, 12 s after its last pass.
pub fn push() -> Ongoing {
    Ongoing {
        id: Uuid::from_u128(201),
        command: Some(PUSH),
        project: Uuid::nil(),
        peer: DESKTOP,
        direction: Direction::Push,
        files: 3,
        passes: 2,
        last: Instant::now().checked_sub(Duration::from_secs(12)),
        now: OnNow::Waiting,
        left: 0,
        stuck: 0,
        slow: false,
    }
}

/// The pull of garden-planner that is on, which found nothing yet.
pub fn pull() -> Ongoing {
    Ongoing {
        id: Uuid::from_u128(202),
        command: Some(PULL),
        peer: LAPTOP,
        direction: Direction::Pull,
        files: 0,
        passes: 0,
        last: None,
        ..push()
    }
}

/// One that Laptop Quiet Finch started, of the project at `at`.
pub fn theirs(s: &UiState, at: usize, direction: Direction) -> Ongoing {
    let id = match direction {
        Direction::Push => 300,
        Direction::Pull => 310,
    };
    Ongoing {
        id: Uuid::from_u128(id + at as u128),
        command: None,
        project: s.projects[at].id,
        peer: LAPTOP,
        direction,
        ..push()
    }
}

/// Turns `on` on, as the core shows it: in the bar and as its command's
/// run. One of this computer is of garden-planner.
pub fn turn_on(s: &mut UiState, mut on: Ongoing) {
    let mut peers = s.peers.iter_mut();
    let peer = peers.find(|p| p.peer.id == on.peer);
    peer.expect("paired").online = on.now != OnNow::Offline;
    if let Some(command) = on.command {
        on.project = s.projects[0].id;
        let mut run = CommandRun::started(None);
        run.clock = RunClock::at(Duration::from_secs(754));
        run.state = Some(on.how());
        run.lines = printed(on.direction);
        s.command_runs.insert(command, run);
    }
    s.continuous.push(on);
}

fn printed(direction: Direction) -> Vec<Arc<OutputLine>> {
    let lines = match direction {
        Direction::Push => [
            "14:02:07  Pushed plan.md and beds.csv.",
            "14:03:31  Pushed plan.md.",
        ],
        Direction::Pull => return Vec::new(),
    };
    lines.map(|l| OutputLine::new(false, l)).into()
}

/// A window with both commands, where `set` changed what is on.
pub fn seeded(set: impl FnOnce(&mut UiState)) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        kept(s);
        set(s);
    });
    fake
}
