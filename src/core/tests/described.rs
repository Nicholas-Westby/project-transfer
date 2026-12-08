//! A command's description: kept as written, and carried wherever its
//! label goes.

use super::*;
use crate::command_text::{CommandText, MAX_COMMAND_DESCRIPTION_CHARS};
use crate::model::{Command, ProjectId, SharedCommand};

fn two_projects(f: &Fixture) -> (ProjectId, ProjectId) {
    for (name, folder) in [("Garden", "garden"), ("Tides", "tides")] {
        f.act(Action::CreateProject {
            name: name.into(),
            folder: f.folder(folder),
        });
    }
    let s = f.core.state();
    (s.projects[0].id, s.projects[1].id)
}

fn commands(f: &Fixture, p: ProjectId) -> Vec<Command> {
    let s = f.core.state();
    let p = s.project(p).unwrap();
    p.commands.iter().filter(|c| !c.deleted).cloned().collect()
}

fn library(f: &Fixture) -> Vec<SharedCommand> {
    f.core.state().shared_commands.clone()
}

fn release(description: &str) -> CommandText {
    CommandText::new("Release", "./release.sh").described(description)
}

#[test]
fn a_new_command_keeps_its_description_trimmed_and_cut_to_length() {
    let f = Fixture::new();
    let (garden, _) = two_projects(&f);
    f.act(Action::AddCommand(
        garden,
        release(" Tags and publishes it. "),
    ));
    assert_eq!(
        commands(&f, garden)[0].description,
        "Tags and publishes it."
    );
    let long = "x".repeat(MAX_COMMAND_DESCRIPTION_CHARS + 1);
    f.act(Action::AddCommand(garden, release(&long)));
    let kept = &commands(&f, garden)[1].description;
    assert_eq!(kept.chars().count(), MAX_COMMAND_DESCRIPTION_CHARS);
    let saved = f.store().load_projects().unwrap();
    assert_eq!(saved[0].commands[0].description, "Tags and publishes it.");
}

#[test]
fn editing_a_command_changes_its_description() {
    let f = Fixture::new();
    let (garden, _) = two_projects(&f);
    f.act(Action::AddCommand(garden, release("Tags it.")));
    let c = commands(&f, garden)[0].id;
    f.act(Action::EditCommand(garden, c, release("")));
    assert_eq!(commands(&f, garden)[0].description, "");
}

#[test]
fn a_shared_commands_description_reaches_every_project_linked_to_it() {
    let f = Fixture::new();
    let (garden, tides) = two_projects(&f);
    f.act(Action::AddSharedCommand(garden, release("Tags it.")));
    let id = library(&f)[0].id;
    assert_eq!(library(&f)[0].description, "Tags it.");
    f.act(Action::LinkSharedCommand(tides, id));
    assert_eq!(commands(&f, tides)[0].description, "Tags it.");
    f.act(Action::EditSharedCommand(
        id,
        release("Tags and publishes it."),
    ));
    for p in [garden, tides] {
        assert_eq!(commands(&f, p)[0].description, "Tags and publishes it.");
    }
    // An edit through a linked command goes to the shared one too.
    let there = commands(&f, tides)[0].id;
    f.act(Action::EditCommand(tides, there, release("Publishes it.")));
    assert_eq!(library(&f)[0].description, "Publishes it.");
    assert_eq!(commands(&f, garden)[0].description, "Publishes it.");
}

#[test]
fn sharing_or_copying_a_command_keeps_its_description() {
    let f = Fixture::new();
    let (garden, tides) = two_projects(&f);
    f.act(Action::AddCommand(garden, release("Tags it.")));
    let c = commands(&f, garden)[0].id;
    f.act(Action::ShareCommand(garden, c));
    assert_eq!(library(&f)[0].description, "Tags it.");
    f.act(Action::CopySharedCommand(tides, library(&f)[0].id));
    let copy = &commands(&f, tides)[0];
    assert_eq!(
        (copy.linked_to, copy.description.as_str()),
        (None, "Tags it.")
    );
}

#[test]
fn unlinking_keeps_the_description() {
    let f = Fixture::new();
    let (garden, _) = two_projects(&f);
    f.act(Action::AddSharedCommand(garden, release("Tags it.")));
    let c = commands(&f, garden)[0].id;
    f.act(Action::UnlinkCommand(garden, c));
    assert_eq!(commands(&f, garden)[0].description, "Tags it.");
    f.act(Action::DeleteSharedCommand(library(&f)[0].id));
    assert_eq!(commands(&f, garden)[0].description, "Tags it.");
}
