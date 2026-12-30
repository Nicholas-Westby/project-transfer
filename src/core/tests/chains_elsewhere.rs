//! A chain that runs commands of another project on this computer, for its
//! user: in that project's folder, by that project's rules, and only while
//! all of it is still as it was looked over.

use super::chains::{did, done, edit_of};
use super::*;
use crate::chain::testing::{chain, step};
use crate::chain::{Args, Chain, CommandRef, Until};
use crate::command_text::CommandText;
use crate::model::groups::Row;
use crate::model::{Command, CommandId, Project, ProjectId};
use crate::secrets::{Secret, SecretId, read_as};
use std::num::NonZeroU32;

/// `Garden` with `Build`, and `Tools` with `Format`.
pub(super) struct Two {
    pub(super) f: Fixture,
    pub(super) garden: ProjectId,
    pub(super) tools: ProjectId,
}

/// Prints the last part of where it runs, and leaves a file there and one
/// where it is told that the chain is.
pub(super) const FORMAT: &str =
    "echo '> format'; echo x > here.txt; echo x > \"$CHAIN_FOLDER/told.txt\"";

pub(super) fn two(format: &str) -> Two {
    let f = Fixture::new();
    let mut ids = Vec::new();
    for (name, label, line) in [
        ("Garden", "Build", "echo '> build'"),
        ("Tools", "Format", format),
    ] {
        f.act(Action::CreateProject {
            name: name.into(),
            folder: f.folder(&name.to_lowercase()),
        });
        let id = f.core.state().projects.last().unwrap().id;
        f.act(Action::AddCommand(id, CommandText::new(label, line)));
        ids.push(id);
    }
    Two {
        f,
        garden: ids[0],
        tools: ids[1],
    }
}

impl Two {
    pub(super) fn all(&self) -> Vec<Project> {
        self.f.core.state().projects.clone()
    }

    pub(super) fn project(&self, id: ProjectId) -> Project {
        self.f.core.state().project(id).unwrap().clone()
    }

    pub(super) fn build(&self) -> CommandId {
        self.project(self.garden).commands[0].id
    }

    pub(super) fn format(&self) -> CommandId {
        self.project(self.tools).commands[0].id
    }

    /// `Format`, as a chain of `Garden` names it.
    pub(super) fn there(&self) -> CommandRef {
        CommandRef::new(self.tools, self.format(), self.garden)
    }

    /// `steps` as the chain `Release` of `Garden`, saved.
    pub(super) fn release(&self, steps: Chain) -> Command {
        let (all, garden) = (self.all(), self.project(self.garden));
        let mut edit = edit_of(&garden, None, steps.clone());
        edit.name = "Release".into();
        edit.seen = steps.texts(&all, &garden);
        self.f.act(Action::SaveChain(edit.into()));
        let saved = self.project(self.garden).commands.last().unwrap().clone();
        assert!(saved.chain.is_some(), "{}", self.f.last_activity().text);
        saved
    }

    pub(super) fn run(&self, c: &Command) -> Action {
        let steps = c.chain.as_ref().unwrap();
        let hash = steps.review(&self.all(), &self.project(self.garden));
        let args = vec![Args::default(); steps.len_steps()];
        Action::RunChain(self.garden, c.id, hash.unwrap(), args)
    }

    fn at(&self, folder: &str, file: &str) -> bool {
        self.f.folder(folder).join(file).exists()
    }

    /// Runs `c` and waits until it says that it waits to run a step again.
    fn waits_after(&self, c: &Command) {
        self.f.act(self.run(c));
        wait_until(&self.f.core, "the wait", |s| {
            let at = s.command_runs[&c.id].at.as_deref();
            at.is_some_and(|at| at.starts_with("Waiting"))
        });
    }

    fn failed(&self, c: &Command) -> String {
        let RunStatus::Failed(why) = done(&self.f, c.id) else {
            panic!("{:?}", self.f.core.state().command_runs[&c.id]);
        };
        why
    }
}

#[test]
fn a_step_of_another_project_runs_there_and_is_told_where_the_chain_is() {
    let t = two(FORMAT);
    let c = t.release(chain([step(t.build()), step(t.there())]));
    t.f.act(t.run(&c));
    assert_eq!(done(&t.f, c.id), RunStatus::Exited(Some(0)));
    assert_eq!(did(&t.f, c.id), "build format");
    assert!(t.at("tools", "here.txt") && !t.at("garden", "here.txt"));
    assert!(t.at("garden", "told.txt") && !t.at("tools", "told.txt"));
    let s = t.f.core.state().clone();
    let printed: Vec<&str> = s.command_runs[&c.id]
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect();
    assert!(printed.contains(&"2 Format · Tools"), "{printed:?}");
    // The step's run is one of its own project's, which says what it was for.
    let row = Row::Here(t.format());
    assert_eq!(s.history.recent(t.garden, row).count(), 0);
    let records: Vec<&str> = s
        .history
        .recent(t.tools, row)
        .map(|r| r.source.as_str())
        .collect();
    assert_eq!(records, ["You · In chain “Release” in “Garden”"]);
    let own = s.history.recent(t.garden, Row::Here(t.build()));
    let own: Vec<&str> = own.map(|r| r.source.as_str()).collect();
    assert_eq!(own, ["You · In chain “Release”"]);
    assert_eq!(s.history.recent(t.garden, Row::Here(c.id)).count(), 1);
}

/// A chain of its own project's commands tells them too, so that a script
/// needs no word on where it is used.
#[test]
fn a_step_of_the_chains_own_project_is_told_where_the_chain_is() {
    let t = two("echo x");
    t.f.act(Action::EditCommand(
        t.garden,
        t.build(),
        CommandText::new("Build", FORMAT),
    ));
    let c = t.release(chain([step(t.build())]));
    t.f.act(t.run(&c));
    assert_eq!(done(&t.f, c.id), RunStatus::Exited(Some(0)));
    assert!(t.at("garden", "here.txt") && t.at("garden", "told.txt"));
}

/// Its own project's saved values go to it, and that project's rate limit
/// counts its runs, whoever starts them.
#[test]
fn a_step_of_another_project_goes_by_that_projects_settings() {
    let t = two("echo \"> $CONFIG_STYLE\"");
    let mut text = t.project(t.tools).commands[0].text();
    text.local.values = [("CONFIG_STYLE".into(), "wide".into())].into();
    text.minimum_s = NonZeroU32::new(600);
    t.f.act(Action::EditCommand(t.tools, t.format(), text));
    let steps = chain([step(t.there()).times(Until::Count, 2), step(t.build())]);
    let c = t.release(steps);
    t.f.act(t.run(&c));
    let why = t.failed(&c);
    assert!(why.contains("rate limit"), "{why}");
    assert_eq!(did(&t.f, c.id), "wide");
    let format = t.project(t.tools).commands[0].clone();
    let hash = Some(crate::commands::command_hash(&format));
    let alone = Action::RunCommand(t.tools, format.id, hash, vec![], vec![]);
    t.f.act(alone);
    let said = t.f.last_activity().text;
    assert!(said.contains("Try again in"), "{said}");
}

/// Those that its user added to the step's own command, and none that only
/// commands of the chain's project get, or of the other one.
#[test]
fn each_step_gets_the_shared_secrets_of_its_own_command_alone() {
    let prints = format!(
        "echo \"> {}/{}\"",
        read_as("SITE_KEY"),
        read_as("REPO_TOKEN")
    );
    let t = two(&prints);
    let text = CommandText::new("Build", &prints);
    t.f.act(Action::EditCommand(t.garden, t.build(), text));
    for (name, value, to) in [
        ("SITE_KEY", "k3y", (t.garden, t.build())),
        ("REPO_TOKEN", "t0ken", (t.tools, t.format())),
    ] {
        let secret = Secret {
            id: SecretId::new_v4(),
            name: name.into(),
            value: value.into(),
        };
        t.f.act(Action::SaveSecret(secret, Some(vec![to])));
    }
    let c = t.release(chain([step(t.build()), step(t.there())]));
    t.f.act(t.run(&c));
    assert_eq!(done(&t.f, c.id), RunStatus::Exited(Some(0)));
    assert_eq!(did(&t.f, c.id), "k3y/ /t0ken");
}

#[test]
fn a_chain_goes_no_further_once_another_projects_part_of_it_changed() {
    type Changes = [(&'static str, fn(&Two)); 4];
    let changes: Changes = [
        ("its text", |t| {
            let text = CommandText::new("Format", "echo '> other'");
            t.f.act(Action::EditCommand(t.tools, t.format(), text));
        }),
        ("the command went", |t| {
            t.f.act(Action::DeleteCommand(t.tools, t.format()));
        }),
        ("its project went", |t| {
            t.f.act(Action::DeleteProject(t.tools));
        }),
        ("the folder it runs in", |t| {
            let folder = t.project(t.tools).primary;
            let to = t.f.folder("elsewhere");
            t.f.act(Action::SetFolderPath(t.tools, folder, to));
        }),
    ];
    for (what, change) in changes {
        let t = two("echo '> format'");
        let mut twice = step(t.build()).times(Until::Count, 2);
        twice.repeat_mut().as_mut().unwrap().wait_s = 1;
        let c = t.release(chain([twice, step(t.there())]));
        t.waits_after(&c);
        change(&t);
        let why = t.failed(&c);
        assert_eq!(
            why,
            "Step 2, `Format · Tools`, or the folder it runs in changed while the chain ran, so \
             the rest of the chain did not run. Look it over before you run it again.",
            "{what}"
        );
        // Not even the step before it runs again, as it may count on this one.
        assert_eq!(did(&t.f, c.id), "build", "{what}");
    }
}

#[test]
fn what_was_looked_over_before_another_project_changed_does_not_run() {
    let t = two("echo '> format'");
    let c = t.release(chain([step(t.there())]));
    let looked = t.run(&c);
    let folder = t.project(t.tools).primary;
    let to = t.f.folder("elsewhere");
    t.f.act(Action::SetFolderPath(t.tools, folder, to));
    t.f.act(looked);
    let said = t.f.last_activity().text;
    assert!(said.contains("The chain changed"), "{said}");
    assert!(!t.f.core.state().command_runs.contains_key(&c.id));
    t.f.act(t.run(&c));
    assert_eq!(done(&t.f, c.id), RunStatus::Exited(Some(0)));
}

/// A chain names a command, and never another chain, whosever it is.
#[test]
fn no_chain_is_a_step_of_another_projects() {
    let t = two("echo '> format'");
    let c = t.release(chain([step(t.build())]));
    let tools = t.project(t.tools);
    let nested = chain([step(CommandRef::new(t.garden, c.id, t.tools))]);
    t.f.act(Action::SaveChain(edit_of(&tools, None, nested).into()));
    assert_eq!(t.project(t.tools).commands.len(), 1);
    assert_eq!(
        t.f.last_activity().text,
        "The command of step 1 is gone from the project Garden. Choose another command for it, or \
         remove the step."
    );
}
