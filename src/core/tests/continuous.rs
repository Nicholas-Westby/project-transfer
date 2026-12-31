//! The commands of a continuous push or pull in the settings of one
//! computer: what a backup keeps of them, and that nothing but their user
//! starts one.

use super::paired::{id, pair};
use super::*;
use crate::model::{CommandId, Direction, ProjectId};
use crate::net::{NetEvent, OnHere, PassHere, Paths};
use crate::remote_commands::{self, Continuous, Stops};

/// A project of `me` with a push to `other` that goes on until its user
/// stops it.
fn kept(me: &Fixture, other: &Fixture) -> (ProjectId, CommandId, Continuous) {
    let project = me.create("Garden", "garden").id;
    let set = Continuous {
        direction: Direction::Push,
        with: Some(id(other)),
        stops: Stops::Never,
    };
    let said = "Notes for the desk".to_string();
    me.act(Action::ContinuousCommand(project, None, set, said));
    (project, me.project().commands[0].id, set)
}

#[test]
fn a_backup_keeps_one_and_its_computer_only_where_that_is_paired() {
    let (me, other) = (Fixture::new(), Fixture::new());
    pair(&me, &other, None, None);
    let (project, command, set) = kept(&me, &other);
    let file = me.dir.path().join("saved.json");
    me.act(Action::Backup(file.clone(), true));
    me.act(Action::DeleteCommand(project, command));
    assert!(me.project().commands.iter().all(|c| c.deleted));
    me.act(Action::Restore(file.clone(), true));
    drop(me.core);

    let dir = me.dir.path();
    let again = AppCore::start_with(store_in(dir), None, opts(dir)).unwrap();
    let s = again.state().clone();
    let back = &s.project(project).unwrap().commands[0];
    assert_eq!(Continuous::of(back), Some(set));
    assert_eq!(back.description, "Notes for the desk");
    // It is there to be run, and no more than that.
    assert!(s.continuous.is_empty());
    assert!(s.command_runs.is_empty());
    drop(again);

    // On a computer that has none paired it has to be told which one.
    let new = tempfile::tempdir().unwrap();
    let store = store_in(new.path());
    store.load_or_create_instance().unwrap();
    crate::backup::replace(&store, &file, false).unwrap();
    let there = store.load_projects().unwrap().pop().unwrap();
    let nobody = Continuous { with: None, ..set };
    assert_eq!(Continuous::of(&there.commands[0]), Some(nobody));
}

#[test]
fn it_is_changed_by_its_user_alone_and_offered_to_nobody() {
    let (me, other) = (Fixture::new(), Fixture::new());
    pair(&me, &other, None, None);
    let (project, command, set) = kept(&me, &other);
    let them = vec![id(&other)];
    me.act(Action::AllowRemoteRuns(project, command, them));
    assert!(remote_commands::offered(&[me.project()], id(&other)).is_empty());
    assert!(!remote_commands::runs_for_others(&me.project().commands[0]));
    // Again for the same computer and way: a project has one of each.
    let twice = Action::ContinuousCommand(project, None, set, String::new());
    me.act(twice);
    assert_eq!(me.project().commands.len(), 1);
    assert_eq!(me.last_activity().kind, ActivityKind::Error);
    let back = Continuous {
        direction: Direction::Pull,
        ..set
    };
    me.act(Action::ContinuousCommand(
        project,
        None,
        back,
        String::new(),
    ));
    assert_eq!(me.project().commands.len(), 2);
}

/// It could reach nobody, and says so instead of being on.
#[test]
fn one_without_a_computer_does_not_start() {
    let (me, other) = (Fixture::new(), Fixture::new());
    pair(&me, &other, None, None);
    let (project, command, _) = kept(&me, &other);
    me.act(Action::Unpair(id(&other)));
    let set = Continuous::of(&me.project().commands[0]).unwrap();
    assert_eq!(set.with, None);
    me.act(Action::RunContinuous(project, command));
    let s = me.core.state().clone();
    assert!(s.continuous.is_empty());
    let said = me.last_activity();
    assert_eq!(said.kind, ActivityKind::Error, "{said:?}");
    let why = "Continuous push has no computer to work with. Choose Edit on its row.";
    assert_eq!(said.text, why);
}

/// One whose file can't be written is tried again and again, and a check for
/// changes that looks at a lot of files would never be through in between.
#[test]
fn a_pass_that_moved_nothing_takes_no_check_back() {
    let (me, other) = (Fixture::new(), Fixture::new());
    pair(&me, &other, None, None);
    let project = me.create("Garden", "garden").id;
    let (core, peer) = (&me.core.core, id(&other));
    let on = uuid::Uuid::new_v4();
    core.others_began(OnHere {
        id: on,
        project,
        peer,
        direction: Direction::Pull,
    });
    let runtime = me.core.runtime.as_ref().unwrap();
    let pass = || {
        let paths = Paths::default();
        Some(PassHere { id: on, paths })
    };
    let pulled = |files| NetEvent::Sent {
        project,
        files,
        pass: pass(),
    };
    let pushed = |files, removed| NetEvent::Received {
        project,
        peer,
        files,
        folders: 0,
        removed,
        kept: 0,
        failed: 1,
        pass: pass(),
    };
    for (event, counted) in [
        (pulled(0), 0),
        (pushed(0, 0), 0),
        (pulled(1), 1),
        (pushed(1, 0), 2),
        (pushed(0, 1), 3),
    ] {
        runtime.block_on(core.other_net_event(event));
        assert_eq!(core.continuous.passes(project, peer), counted);
    }
}
