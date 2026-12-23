//! How long a name may be, where this computer's user gives one to a
//! command, a chain, a project or the computer itself. Other computers keep
//! the start of a longer one only.

use super::chains::edit_of;
use super::*;
use crate::chain::testing::{chain, step};
use crate::command_text::CommandText;
use crate::model::Project;

const WHY: &str = "The name is over 100 characters. Give it a shorter one.";

fn long(n: usize) -> String {
    "é".repeat(n)
}

fn refused(f: &Fixture, a: Action) {
    f.act(a);
    let said = f.last_activity();
    assert_eq!((said.kind, said.text.as_str()), (ActivityKind::Error, WHY));
}

/// Garden with `Build` and a chain that runs it, both shared.
fn garden() -> (Fixture, Project) {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let build = CommandText::new("Build", "make");
    f.act(Action::AddSharedCommand(p.id, build));
    let p = f.project();
    let mut steps = edit_of(&p, None, chain([step(p.commands[0].id)]));
    steps.share = true;
    f.act(Action::SaveChain(steps.into()));
    let p = f.project();
    assert_eq!(p.commands.len(), 2, "{}", f.last_activity().text);
    (f, p)
}

#[test]
fn a_new_name_is_held_to_what_other_computers_keep_of_one() {
    let (f, p) = garden();
    let text = |n| CommandText::new(long(n), "make");
    let steps = |n| {
        let mut e = edit_of(&p, None, chain([step(p.commands[0].id)]));
        e.name = long(n);
        Action::SaveChain(e.into())
    };
    refused(&f, Action::AddCommand(p.id, text(101)));
    refused(&f, Action::AddSharedCommand(p.id, text(101)));
    refused(&f, steps(101));
    assert_eq!(f.project().commands.len(), 2);
    f.act(Action::AddCommand(p.id, text(100)));
    f.act(steps(100));
    assert_eq!(f.project().commands.len(), 4);
}

/// One saved before there was a limit: all else about it can be changed.
#[test]
fn a_longer_name_stays_until_it_is_edited() {
    let (f, p) = garden();
    let [build, steps] = &p.commands[..] else {
        panic!("{p:?}")
    };
    {
        let shared = &f.core.core.shared;
        shared.projects.blocking_write()[0]
            .commands
            .iter_mut()
            .for_each(|c| c.label = long(120));
        let mut library = shared.shared_commands.blocking_write();
        library.iter_mut().for_each(|s| s.label = long(120));
    }
    let library = build.linked_to.unwrap();
    let chain = |n| {
        let mut e = edit_of(&p, Some(steps.id), steps.chain.clone().unwrap());
        (e.name, e.description) = (long(n), "Builds it.".into());
        Action::SaveChain(e.into())
    };
    let text = |n, line| CommandText::new(long(n), line);
    f.act(Action::EditCommand(p.id, build.id, text(120, "make all")));
    assert_eq!(f.project().commands[0].line, "make all");
    f.act(Action::EditSharedCommand(library, text(120, "make it")));
    assert_eq!(f.project().commands[0].line, "make it");
    f.act(chain(120));
    assert_eq!(f.project().commands[1].description, "Builds it.");
    // Shorter, and still too long.
    refused(&f, Action::EditCommand(p.id, build.id, text(119, "ls")));
    refused(&f, Action::EditSharedCommand(library, text(119, "ls")));
    refused(&f, chain(119));
    assert_eq!(f.project().commands[0].line, "make it");
    f.act(chain(100));
    assert_eq!(f.project().commands[1].label, long(100));
}

#[test]
fn a_project_and_this_computer_are_held_to_the_same() {
    let f = Fixture::new();
    let new = Action::CreateProject {
        name: long(101),
        folder: f.folder("app"),
    };
    refused(&f, new);
    assert!(f.core.state().projects.is_empty());
    let p = f.create("Garden", "app");
    refused(&f, Action::RenameProject(p.id, long(101)));
    refused(&f, Action::Rename(long(101)));
    f.act(Action::RenameProject(p.id, long(100)));
    assert_eq!(f.project().name, long(100));
    f.act(Action::Rename(long(100)));
    assert_eq!(f.core.state().me.name, long(100));
}
