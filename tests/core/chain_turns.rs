//! A chain's step that pushes keeps out of the way of a transfer in the
//! window, and takes its turn with a continuous push.

use crate::chain_support::{chain, step};
use crate::chain_two::{OK, ended, saved, start};
use crate::core_support::batch::read;
use crate::core_support::continuous::{Two, arrives, save, two};
use crate::core_support::wait;
use project_transfer::chain::{BuiltIn, Task, With};
use project_transfer::core::{Action, TransferState, UiState};
use project_transfer::model::{CommandId, Direction};

/// A chain that pushes the project to B, under way.
fn pushes(t: &Two) -> CommandId {
    let peer = t.a.state().peer(t.b_id).unwrap().peer.clone();
    let push = BuiltIn {
        task: Task::PushFiles,
        with: Some(With::of(&peer)),
        over: false,
    };
    let id = saved(&t.a, t.web, chain([step(push)]));
    start(&t.a, t.web, id);
    id
}

/// What the run of `id` says that it is at.
fn at(s: &UiState, id: CommandId) -> &str {
    let run = s.command_runs.get(&id);
    run.and_then(|r| r.at.as_deref()).unwrap_or_default()
}

#[test]
fn a_push_makes_room_for_a_transfer_in_the_window_and_starts_over_after() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("film.bin", "x")]);
    let film = "0123456789abcdef".repeat(2 << 20);
    save(&t.here.join("film.bin"), &film);
    // Some seconds, which are told of.
    t.door.slow(20);
    let id = pushes(&t);
    wait(&t.a, "the file to be on its way", |s| {
        at(s, id).contains(" of ")
    });
    t.a.act(Action::Prepare(t.ask(Direction::Push)));
    wait(&t.a, "the preview", |s| {
        matches!(s.transfer, TransferState::Ready(_))
    });
    assert_eq!(read(&t.there.join("film.bin")), "x", "no half of it");
    t.door.slow(0);
    wait(&t.a, "it to wait for the preview", |s| {
        at(s, id).contains("Waiting for the transfer in the window")
    });
    assert_eq!(read(&t.there.join("film.bin")), "x");
    t.a.act(Action::DismissTransfer);
    let (status, said) = ended(&t.a, id);
    assert_eq!(status, OK, "{said:#?}");
    assert_eq!(read(&t.there.join("film.bin")), film);
    let made_way = said
        .iter()
        .filter(|l| l.contains("Made way for a transfer in the window"));
    assert_eq!(made_way.count(), 1, "{said:#?}");
}

/// Both take what changed to B, and whichever comes second finds it there.
#[test]
fn a_push_and_a_continuous_push_take_turns() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("plan.md", "one"), ("b.md", "b")]);
    let on = t.on(Direction::Push);
    for n in 0..5 {
        let text = format!("save {n}");
        save(&t.here.join("plan.md"), &text);
        save(&t.here.join("b.md"), &text);
        let (status, said) = ended(&t.a, pushes(&t));
        assert_eq!(status, OK, "{said:#?}");
        arrives(&t.there.join("plan.md"), &text);
        arrives(&t.there.join("b.md"), &text);
    }
    t.waits(on);
    let s = t.a.state();
    let going = s.ongoing(on).expect("it is still on");
    assert!(!going.needs_a_look(), "{going:?}");
}
