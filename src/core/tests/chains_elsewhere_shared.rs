//! What reaches a chain that has a command of another project from outside
//! it: edits and deletions there, the shared library and a restored backup.

use super::chains::edit_of;
use super::chains_elsewhere::{Two, two};
use super::paired::{id, pair};
use super::*;
use crate::chain::testing::{chain, step};
use crate::chain::{Chain, CommandRef};
use crate::command_text::CommandText;
use crate::model::{Command, LocalShare, ProjectId};
use crate::remote_commands::{allowed, offered, paused};

/// `Garden`'s chain `Release` runs its `Build` and the `Format` of `Tools`
/// for the sandbox, which may run neither by itself.
fn host() -> (Two, Fixture, Command) {
    let (t, sandbox) = (two("echo format"), Fixture::new());
    pair(&t.f, &sandbox, None, None);
    let steps = chain([step(t.build()), step(t.there())]);
    let (all, garden) = (t.all(), t.project(t.garden));
    let mut edit = edit_of(&garden, None, steps.clone());
    edit.name = "Release".into();
    edit.seen = steps.texts(&all, &garden);
    edit.computers = vec![id(&sandbox)];
    t.f.act(Action::SaveChain(edit.into()));
    let release = t.project(t.garden).commands[1].clone();
    (t, sandbox, release)
}

impl Two {
    fn live(&self, project: ProjectId, id: uuid::Uuid) -> Command {
        let commands = self.project(project).commands;
        commands.into_iter().find(|c| c.id == id).unwrap()
    }

    fn runs_for(&self, c: &Command, who: &Fixture) -> bool {
        let c = self.live(self.garden, c.id);
        allowed(&self.all(), &self.project(self.garden), &c, id(who))
    }

    fn said(&self) -> String {
        self.f.last_activity().text
    }
}

#[test]
fn a_computer_gets_another_projects_command_with_the_chain_alone() {
    let (t, sandbox, release) = host();
    assert!(t.runs_for(&release, &sandbox));
    let all = t.all();
    let list = offered(&all, id(&sandbox));
    let labels: Vec<&str> = list.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["Release"]);
    let steps = list[0].chain.as_ref().unwrap().chain.numbered();
    assert_eq!(steps[1].1.command.project.as_deref(), Some("Tools"));
    let format = t.live(t.tools, t.format());
    assert_eq!(format.remote, None, "its row says nothing of it");
}

/// What its user writes here is what the chain runs next, and they are told
/// so where they write it. What comes from elsewhere waits for them.
#[test]
fn an_edit_in_another_project_reaches_the_chain_and_says_so() {
    let (t, sandbox, release) = host();
    t.f.act(Action::EditCommand(
        t.tools,
        t.format(),
        CommandText::new("Format", "echo format --all"),
    ));
    assert_eq!(
        t.said(),
        "Saved command `Format`. The chain `Release` in `Garden`, which other computers run, \
         runs it as it is now."
    );
    assert!(t.runs_for(&release, &sandbox));
    let mut all = t.all();
    all[1].commands[0].line = "echo from elsewhere".into();
    let chain = &all[0].commands[1];
    assert!(paused(&all, &all[0], chain));
    assert!(offered(&all, id(&sandbox)).is_empty());
}

#[test]
fn deleting_what_a_chain_runs_elsewhere_holds_it_back() {
    let (t, sandbox, release) = host();
    t.f.act(Action::DeleteCommand(t.tools, t.format()));
    assert!(!t.runs_for(&release, &sandbox));
    let check = |t: &Two, id| {
        let steps = t.live(t.garden, id).chain.unwrap();
        steps.check(&t.all(), &t.project(t.garden)).unwrap_err()
    };
    let why = check(&t, release.id);
    assert!(why.contains("gone from the project Tools"), "{why}");

    let (t, sandbox, release) = host();
    t.f.act(Action::DeleteProject(t.tools));
    assert!(!t.runs_for(&release, &sandbox));
    let why = check(&t, release.id);
    assert!(why.contains("no longer on this computer"), "{why}");
    // Its text isn't one that the chain may run again unseen.
    let texts = t.live(t.garden, release.id).remote.unwrap().texts;
    assert_eq!(texts.len(), 1, "{texts:?}");
    assert_eq!(texts[0].command, t.build().into());
}

/// A shared script that `Tools` has a link to is edited in one place, for
/// the chains of every project that runs it.
#[test]
fn an_edit_of_a_shared_script_goes_into_other_projects_chains() {
    let (t, sandbox, release) = host();
    t.f.act(Action::ShareCommand(t.tools, t.format()));
    let shared = t.live(t.tools, t.format()).linked_to.unwrap();
    t.f.act(Action::EditSharedCommand(
        shared,
        CommandText::new("Format", "echo format --all"),
    ));
    assert!(
        t.said().ends_with(
            " The chain `Release` in `Garden`, which other computers run, runs it as it is now."
        ),
        "{}",
        t.said()
    );
    assert!(t.runs_for(&release, &sandbox));
    // Unlinked it has the same text, which was allowed.
    t.f.act(Action::UnlinkCommand(t.tools, t.format()));
    assert!(t.runs_for(&release, &sandbox));
}

fn shared_steps(t: &Two, key: uuid::Uuid) -> Chain {
    let s = t.f.core.state();
    let entry = s.shared_commands.iter().find(|s| s.id == key).unwrap();
    let Some(LocalShare::Chain(steps)) = &entry.local else {
        panic!("{entry:?}");
    };
    steps.clone()
}

/// Shared with other projects, the chain goes on running that project's own
/// command there: it is no script that each project gets a copy of.
#[test]
fn a_shared_chain_runs_the_same_command_of_the_other_project_everywhere() {
    let (t, _sandbox, release) = host();
    t.f.act(Action::ShareCommand(t.garden, release.id));
    let key = t.live(t.garden, release.id).linked_to.unwrap();
    let direct = CommandRef {
        id: t.format(),
        project: Some(t.tools),
    };
    assert_eq!(shared_steps(&t, key).commands()[1], direct);
    assert_eq!(t.f.core.state().shared_commands.len(), 2, "with `Build`");
    assert_eq!(t.live(t.tools, t.format()).linked_to, None);

    t.f.act(Action::CreateProject {
        name: "Site".into(),
        folder: t.f.folder("site"),
    });
    let site = t.all()[2].id;
    t.f.act(Action::LinkSharedCommand(site, key));
    let p = t.project(site);
    let steps = p.commands[1].chain.clone().unwrap();
    assert_eq!(steps.commands(), [p.commands[0].id.into(), direct]);
    assert_eq!(steps.check(&t.all(), &p), Ok(()));

    // In the project that has the command, it is one of its own.
    t.f.act(Action::LinkSharedCommand(t.tools, key));
    let tools = t.project(t.tools);
    let mine = tools.commands.last().unwrap().clone();
    let build = tools.commands[1].id;
    assert_eq!(
        mine.chain.as_ref().unwrap().commands(),
        [build.into(), t.format().into()]
    );
    // Saved from there, it stays that command for the others all the same.
    let mut edit = edit_of(&tools, Some(mine.id), mine.chain.unwrap());
    edit.name = "Release all".into();
    t.f.act(Action::SaveChain(edit.into()));
    assert_eq!(shared_steps(&t, key).commands()[1], direct);
    assert_eq!(t.live(t.tools, t.format()).linked_to, None);
    for (project, id) in [(site, p.commands[1].id), (t.garden, release.id)] {
        let c = t.live(project, id);
        assert_eq!(c.label, "Release all");
        assert_eq!(c.chain.unwrap().commands()[1], direct);
    }

    // Once that project is gone, no other one can take the chain in.
    t.f.act(Action::DeleteProject(t.tools));
    t.f.act(Action::CreateProject {
        name: "Late".into(),
        folder: t.f.folder("late"),
    });
    let late = t.all().last().unwrap().id;
    t.f.act(Action::LinkSharedCommand(late, key));
    assert_eq!(
        t.said(),
        "The project of step 2 is no longer on this computer. Choose another command for it, or \
         remove the step."
    );
    assert!(t.project(late).commands.is_empty());
}

/// In the project that has it, a shared script and that very command read
/// the same. Saving the chain there makes neither the other.
#[test]
fn a_command_that_a_shared_chain_runs_both_ways_stays_both() {
    let (t, _sandbox, release) = host();
    t.f.act(Action::ShareCommand(t.garden, release.id));
    let key = t.live(t.garden, release.id).linked_to.unwrap();
    t.f.act(Action::CreateProject {
        name: "Site".into(),
        folder: t.f.folder("site"),
    });
    let site = t.all()[2].id;
    t.f.act(Action::LinkSharedCommand(site, key));
    let p = t.project(site);
    let there = CommandRef {
        id: t.build(),
        project: Some(t.garden),
    };
    let steps = chain([step(p.commands[0].id), step(there), step(t.there())]);
    let mut edit = edit_of(&p, Some(p.commands[1].id), steps.clone());
    edit.seen = steps.texts(&t.all(), &p);
    t.f.act(Action::SaveChain(edit.into()));
    let both = shared_steps(&t, key);
    let script = t.live(t.garden, t.build()).linked_to.unwrap();
    assert_eq!(both.commands(), [script.into(), there, t.there()]);

    let garden = t.project(t.garden);
    let steps = t.live(t.garden, release.id).chain.unwrap();
    assert_eq!(steps.commands(), [t.build().into(), t.there()]);
    assert_eq!(steps.len_steps(), 3);
    let mut edit = edit_of(&garden, Some(release.id), steps.clone());
    edit.name = "Release all".into();
    edit.seen = steps.texts(&t.all(), &garden);
    t.f.act(Action::SaveChain(edit.into()));
    assert_eq!(t.live(site, p.commands[1].id).label, "Release all");
    assert_eq!(shared_steps(&t, key), both);
}

fn restarted(t: Two) -> (tempfile::TempDir, AppCore) {
    let Fixture { dir, core } = t.f;
    drop(core);
    let again = AppCore::start_with(store_in(dir.path()), None, opts(dir.path())).unwrap();
    (dir, again)
}

#[test]
fn a_backup_brings_such_a_chain_back_as_it_was() {
    let (t, sandbox, release) = host();
    let path = t.f.dir.path().join("all.json");
    t.f.act(Action::Backup(path.clone(), true));
    t.f.act(Action::DeleteCommand(t.garden, release.id));
    t.f.act(Action::Restore(path, true));
    let (garden, there) = (t.garden, t.there());
    let (_dir, core) = restarted(t);
    let s = core.state();
    let p = s.project(garden).unwrap();
    let c = p.commands.iter().find(|c| c.id == release.id).unwrap();
    assert!(!c.deleted);
    assert_eq!(c.chain.as_ref().unwrap().commands()[1], there);
    assert!(allowed(&s.projects, p, c, id(&sandbox)));
}

/// Whoever edits a backup, or takes one from another time, may leave a
/// project out.
#[test]
fn a_backup_without_the_other_project_says_what_the_chain_lacks() {
    let (t, sandbox, release) = host();
    let path = t.f.dir.path().join("all.json");
    t.f.act(Action::Backup(path.clone(), true));
    let text = std::fs::read_to_string(&path).unwrap();
    let mut saved: serde_json::Value = serde_json::from_str(&text).unwrap();
    let projects = saved["projects"].as_array_mut().unwrap();
    projects.retain(|p| p["name"] == "Garden");
    std::fs::write(&path, saved.to_string()).unwrap();
    t.f.act(Action::Restore(path, true));
    let (garden, tools) = (t.garden, t.project(t.tools));
    let (_dir, core) = restarted(t);
    let s = core.state();
    let p = s.project(garden).unwrap();
    let c = p.commands.iter().find(|c| c.id == release.id).unwrap();
    let steps = c.chain.as_ref().unwrap();
    let why = steps.check(&s.projects, p).unwrap_err();
    let gone = "The project of step 2 is no longer on this computer.";
    assert!(why.starts_with(gone), "{why}");
    // Nor does it run for the sandbox again once a project of that id comes.
    let with = [s.projects.clone(), vec![tools]].concat();
    assert_eq!(steps.check(&with, &with[0]), Ok(()));
    let c = with[0].commands.iter().find(|c| c.id == release.id);
    assert!(!allowed(&with, &with[0], c.unwrap(), id(&sandbox)));
}
