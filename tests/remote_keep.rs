//! A command kept on this computer stays there. Deleting it, unticking
//! the computers it ran for or unpairing one sends none of its text to
//! another computer; it travels again only when its user says so.

mod core_support;
mod remote_support;

use project_transfer::command_text::CommandText;
use project_transfer::core::Action;
use project_transfer::model::{Command, CommandId, ProjectId};
use project_transfer::transfer::commands::wire_commands;
use remote_support::*;
use std::path::Path;

const SECRET: &str = "curl -H 'Authorization: Bearer hunter2' https://api.internal/me";

/// Garden on the host with `Who am I`, which the sandbox runs. Kept from
/// the moment it is made, so its text has never left the host.
fn kept(pair: &Pair, dir: &Path) -> (ProjectId, CommandId) {
    let garden = project(&pair.host, dir, "garden");
    pair.host.act(Action::AddCommandFor(
        garden,
        CommandText::new("Who am I", SECRET),
        vec![pair.sandbox_id],
    ));
    pair.host.settle();
    let id = pair.host.state().project(garden).unwrap().commands[0].id;
    let out = sent(pair, garden, id);
    assert_eq!((out.deleted, out.line.as_str()), (true, ""));
    (garden, id)
}

/// The command as the host sends it to every computer it exchanges
/// garden's commands with.
fn sent(pair: &Pair, garden: ProjectId, id: CommandId) -> Command {
    let commands = pair.host.state().project(garden).unwrap().commands.clone();
    let wire = wire_commands(&commands);
    wire.into_iter().find(|c| c.id == id).unwrap()
}

#[test]
fn deleting_it_sends_nothing_of_its_text() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let (garden, id) = kept(&pair, dh.path());
    pair.host.act(Action::DeleteCommand(garden, id));
    pair.host.settle();
    let gone = sent(&pair, garden, id);
    assert!(gone.deleted);
    assert_eq!(
        (
            gone.label.as_str(),
            gone.line.as_str(),
            gone.description.as_str()
        ),
        ("", "", "")
    );
    // Nor is it left on the host to go out some later day.
    let stored = std::fs::read_to_string(dh.path().join("home/projects.json")).unwrap();
    assert!(!stored.contains("hunter2"), "{stored}");
    assert!(said(&pair.host, "Deleted command `Who am I`."));
}

#[test]
fn unpairing_the_only_computer_it_ran_for_leaves_it_here() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let (garden, id) = kept(&pair, dh.path());
    pair.host.act(Action::Unpair(pair.sandbox_id));
    pair.host.settle();
    let after = sent(&pair, garden, id);
    assert_eq!((after.deleted, after.line.as_str()), (true, ""));
    // The host's user still has it, to run or to tick another computer for.
    let s = pair.host.state();
    let mine = &s.project(garden).unwrap().commands[0];
    assert_eq!((mine.deleted, mine.line.as_str()), (false, SECRET));
    assert!(mine.remote.as_ref().is_some_and(|r| r.computers.is_empty()));
    let told = s.activity.iter().any(|l| {
        l.text.starts_with("Unpaired ")
            && l.text.ends_with("What it ran here stays on this computer.")
    });
    assert!(told, "{:#?}", s.activity);
}

#[test]
fn it_travels_again_only_when_its_user_says_so() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let (garden, id) = kept(&pair, dh.path());
    pair.host.act(Action::AllowRemoteRuns(garden, id, vec![]));
    pair.host.settle();
    let unticked = sent(&pair, garden, id);
    assert_eq!((unticked.deleted, unticked.line.as_str()), (true, ""));
    assert!(said(
        &pair.host,
        "`Who am I` no longer runs for other computers. It still stays on this computer."
    ));

    pair.host.act(Action::LetCommandTravel(garden, id));
    pair.host.settle();
    let freed = sent(&pair, garden, id);
    assert_eq!((freed.deleted, freed.line.as_str()), (false, SECRET));
    assert!(
        freed.updated_at_ms > unticked.updated_at_ms,
        "it wins over its deletion"
    );
    assert!(said(
        &pair.host,
        "`Who am I` travels with `garden` again: the next transfer sends it to the other \
         computers."
    ));
}
