//! The parts that need no second computer; `tests/core/continuous*.rs` has
//! the rest.

use super::state::{OnNow, Ongoing};
use super::words::End;
use crate::core::tests::Fixture;
use crate::core::{CommandRun, RunStatus};
use crate::model::Direction;
use crate::transfer::continuous::OverThere;
use uuid::Uuid;

fn on(command: Uuid, now: OnNow) -> Ongoing {
    Ongoing {
        id: Uuid::new_v4(),
        command: Some(command),
        project: Uuid::from_u128(1),
        peer: Uuid::from_u128(2),
        direction: Direction::Push,
        files: 0,
        passes: 0,
        last: None,
        now,
        left: 0,
        stuck: 0,
        slow: false,
    }
}

/// A restore and an update wait for what would be cut short.
#[test]
fn one_that_only_waits_keeps_the_app_from_nothing() {
    let f = Fixture::new();
    let core = &f.core.core;
    let (id, other) = (Uuid::from_u128(3), Uuid::from_u128(4));
    let shows = |now| {
        core.ui.update(|s| {
            s.command_runs.insert(id, CommandRun::started(None));
            s.continuous = vec![on(id, now)];
        })
    };
    for now in [
        OnNow::Starting,
        OnNow::Waiting,
        OnNow::Offline,
        OnNow::GivesWay,
        OnNow::Queues,
        OnNow::Trouble,
    ] {
        shows(now);
        assert!(!core.at_work(), "{now:?}");
    }
    shows(OnNow::Moving {
        files: 3,
        percent: None,
    });
    assert!(core.at_work(), "files are on their way");
    shows(OnNow::Waiting);
    core.ui.update(|s| {
        s.command_runs.insert(other, CommandRun::started(None));
    });
    assert!(core.at_work(), "a command of its user runs");
    core.ui.update(|s| {
        s.command_runs.get_mut(&other).unwrap().status = RunStatus::Exited(Some(0));
    });
    assert!(!core.at_work());
}

#[test]
fn whose_files_go_where_does_not_depend_on_who_started_it() {
    let own = |direction| Ongoing {
        direction,
        ..on(Uuid::nil(), OnNow::Waiting)
    };
    let theirs = |direction| Ongoing {
        command: None,
        ..own(direction)
    };
    assert!(!own(Direction::Push).to_here() && own(Direction::Pull).to_here());
    assert!(theirs(Direction::Push).to_here() && !theirs(Direction::Pull).to_here());
}

/// To tell a computer that is off takes as long as the app lets it, and that
/// long it wouldn't close.
#[test]
fn an_app_that_closes_tells_only_computers_that_are_there() {
    assert!(End::Quit.is_news(false));
    assert!(!End::Quit.is_news(true));
    // Its user goes on meanwhile, and it may be back.
    assert!(End::Stopped.is_news(true));
    assert!(!End::There(OverThere::Stopped).is_news(false));
}
