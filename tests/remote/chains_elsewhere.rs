//! A chain with a command of another project, run by a paired computer: it
//! runs in that project's folder, for that computer as a part of the chain
//! alone, and only as this computer's user saved it.

use crate::chain_support::{chain, step, untimed};
use crate::core_support::wait;
use crate::remote_support::*;
use project_transfer::chain::CommandRef;
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, Approval, RunStatus};
use project_transfer::model::{CommandId, ProjectId};
use tempfile::TempDir;

/// `garden` has `Build`, and `tools` has `Format`, on the host.
struct Two {
    pair: Pair,
    garden: ProjectId,
    tools: ProjectId,
    build: CommandId,
    format: CommandId,
    dh: TempDir,
    _ds: TempDir,
}

const FORMAT: &str = "echo formatted; echo x > here; echo x > \"$CHAIN_FOLDER/told\"";

fn two() -> Two {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let tools = project(&pair.host, dh.path(), "tools");
    Two {
        build: command(&pair.host, garden, "Build", "echo built"),
        format: command(&pair.host, tools, "Format", FORMAT),
        pair,
        garden,
        tools,
        dh,
        _ds: ds,
    }
}

impl Two {
    fn there(&self) -> CommandRef {
        CommandRef::new(self.tools, self.format, self.garden)
    }

    /// `Release` of `garden`, which the sandbox may run.
    fn release(&self) -> CommandId {
        let steps = chain([step(self.build), step(self.there())]);
        self.pair.offered_chain(self.garden, "Release", steps)
    }

    fn has(&self, file: &str) -> bool {
        self.dh.path().join("src").join(file).exists()
    }

    fn refused(&self, release: CommandId) -> String {
        self.pair.run(self.garden, release, &[]);
        let run = self.pair.finished(release);
        let RunStatus::Failed(why) = &run.status else {
            panic!("it ran: {run:?}");
        };
        assert_eq!(printed(&run), []);
        assert!(!self.pair.host.state().command_runs.contains_key(&release));
        why.clone()
    }

    fn approval(&self) -> std::sync::Arc<Approval> {
        wait(&self.pair.host, "a request", |s| !s.approvals.is_empty());
        self.pair.host.state().approvals[0].clone()
    }
}

#[test]
fn it_runs_in_the_other_projects_folder_and_says_so() {
    let t = two();
    let release = t.release();
    let known = t.pair.sandbox.state().remote_commands[&t.pair.host_id].clone();
    let labels: Vec<&str> = known.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["Release"], "the chain is all it is told of");
    let outline = known[0].chain.as_ref().unwrap();
    let steps = outline.chain.numbered();
    let told: Vec<_> = steps
        .iter()
        .map(|(_, s)| (s.command.label.as_str(), s.command.project.as_deref()))
        .collect();
    assert_eq!(told, [("Build", None), ("Format", Some("tools"))]);
    assert_eq!(steps[1].1.command.folder, None, "no path of the host's");

    t.pair.run(t.garden, release, &[]);
    let run = t.pair.finished(release);
    assert_eq!(run.status, RunStatus::Exited(Some(0)), "{run:?}");
    let lines: Vec<_> = printed(&run)
        .into_iter()
        .map(|(_, line)| untimed(line))
        .collect();
    assert_eq!(
        lines,
        [
            "1 Build",
            "built",
            "Build passed in <time>.",
            "2 Format · tools",
            "formatted",
            "Format passed in <time>.",
        ]
    );
    assert!(t.has("tools/here") && !t.has("garden/here"));
    assert!(t.has("garden/told") && !t.has("tools/told"));

    // By itself it runs for the sandbox in neither project.
    for project in [t.tools, t.garden] {
        t.pair.run(project, t.format, &[]);
        let key = (t.pair.host_id, project, t.format);
        wait(&t.pair.sandbox, "the refusal", |s| {
            let run = s.remote_runs.get(&key);
            run.is_some_and(|r| r.status != RunStatus::Running)
        });
        let alone = t.pair.sandbox.state().remote_runs[&key].clone();
        let RunStatus::Failed(why) = &alone.status else {
            panic!("it ran: {alone:?}");
        };
        assert!(why.contains("doesn't run that command"), "{why}");
    }
}

/// What the sandbox looked over is what runs, whichever project of the
/// host's an edit was in.
#[test]
fn an_edit_in_the_other_project_is_the_askers_to_look_over_first() {
    let t = two();
    let release = t.release();
    let seen = t.pair.stamp(release).unwrap();
    let text = CommandText::new("Format", "echo other");
    t.pair
        .host
        .act(Action::EditCommand(t.tools, t.format, text));
    t.pair.host.settle();
    t.pair.sandbox.act(Action::RunRemote {
        peer: t.pair.host_id,
        run: project_transfer::protocol::RunOf {
            project: t.garden,
            command: release,
            chain: Some(seen.clone()),
            inputs: vec![],
        },
        files: vec![],
    });
    t.pair.sandbox.settle();
    let run = t.pair.finished(release);
    let RunStatus::Failed(why) = &run.status else {
        panic!("it ran: {run:?}");
    };
    assert!(why.contains("`Release` changed on"), "{why}");
    wait(&t.pair.sandbox, "the sandbox to hear of the edit", |s| {
        let known = &s.remote_commands[&t.pair.host_id];
        let outline = known.iter().find(|c| c.id == release);
        outline.is_some_and(|c| c.chain.as_ref().is_some_and(|o| o.stamp != seen))
    });
    t.pair.run(t.garden, release, &[]);
    let run = t.pair.finished(release);
    assert_eq!(run.status, RunStatus::Exited(Some(0)));
    assert!(printed(&run).contains(&(false, "other")), "{run:?}");
}

#[test]
fn a_gated_step_of_another_project_asks_and_names_the_chain_and_its_project() {
    let t = two();
    t.pair.host.act(Action::EditRemote(
        t.tools,
        t.format,
        CommandText::new("Format", FORMAT),
        vec![t.pair.sandbox_id],
        true,
    ));
    t.pair.host.settle();
    let release = t.release();
    t.pair.run(t.garden, release, &[]);
    let ask = t.approval();
    assert_eq!(ask.command.id, t.format);
    assert_eq!((ask.project, ask.name.as_str()), (t.tools, "tools"));
    assert_eq!(ask.step_of.as_deref(), Some("“Release” in “garden”"));
    assert_eq!(ask.folders, [t.dh.path().join("src").join("tools")]);
    assert!(!t.has("tools/here"), "it ran before the answer");
    t.pair.host.act(Action::AnswerRun(ask.id, true));
    let run = t.pair.finished(release);
    assert_eq!(run.status, RunStatus::Exited(Some(0)), "{run:?}");
    assert!(t.has("tools/here"));
}

/// One approval covers every step, shown with where each of them runs. A
/// folder that is another one by the time of the answer was never shown.
#[test]
fn approving_a_gated_chain_holds_for_the_folder_that_was_shown() {
    for moves in [false, true] {
        let t = two();
        let steps = chain([step(t.build), step(t.there())]);
        let host = t.pair.host.state();
        let p = host.project(t.garden).unwrap();
        let to = [t.pair.sandbox_id];
        let mut edit = crate::chain_support::new_chain_in(&host.projects, p, "Release", steps, &to);
        edit.gated = true;
        drop(host);
        t.pair.host.act(Action::SaveChain(edit.into()));
        t.pair.host.settle();
        t.pair.sandbox.act(Action::SelectPeer(t.pair.host_id));
        wait(&t.pair.sandbox, "the chain", |s| {
            let known = s.remote_commands.get(&t.pair.host_id);
            known.is_some_and(|all| !all.is_empty())
        });
        let known = t.pair.sandbox.state().remote_commands[&t.pair.host_id].clone();
        let release = known[0].id;
        t.pair.run(t.garden, release, &[]);
        let ask = t.approval();
        let steps = ask.chain.as_ref().unwrap().numbered();
        let folder = t.dh.path().join("src").join("tools");
        assert_eq!(steps[1].1.command.folder.as_deref(), Some(&*folder));
        if moves {
            let to = t.dh.path().join("src").join("other");
            std::fs::create_dir_all(&to).unwrap();
            let host = t.pair.host.state();
            let primary = host.project(t.tools).unwrap().primary;
            drop(host);
            t.pair.host.act(Action::SetFolderPath(t.tools, primary, to));
            t.pair.host.settle();
        }
        t.pair.host.act(Action::AnswerRun(ask.id, true));
        let run = t.pair.finished(release);
        let ran = run.status == RunStatus::Exited(Some(0));
        assert_eq!((ran, t.has("tools/here")), (!moves, !moves), "{run:?}");
        assert!(!t.has("other/here"));
    }
}

#[test]
fn a_step_of_a_project_without_a_folder_here_stops_the_chain_before_its_first() {
    let t = two();
    let release = t.release();
    // As for a project that came from another computer and was never placed.
    let path = t.dh.path().join("home").join("projects.json");
    let host_id = t.pair.host_id;
    drop(t.pair.host);
    let text = std::fs::read_to_string(&path).unwrap();
    let mut all: serde_json::Value = serde_json::from_str(&text).unwrap();
    let tools = all.as_array_mut().unwrap();
    let tools = tools.iter_mut().find(|p| p["name"] == "tools").unwrap();
    tools["folders"][0]["local_path"] = serde_json::Value::Null;
    std::fs::write(&path, all.to_string()).unwrap();
    let host = crate::core_support::start(t.dh.path());
    let to = format!("127.0.0.1:{}", host.port());
    t.pair.sandbox.act(Action::AddByAddress(to.clone()));
    // Where it is listed, which is where it is called first. Its port is
    // another one where the old one wasn't free again in time.
    wait(&t.pair.sandbox, "the host to be back", |s| {
        let mut listed = s.discovered.iter().filter(|d| d.id == host_id);
        listed.any(|d| d.addrs.iter().any(|at| at.to_string() == to))
    });
    let t = Two {
        pair: Pair { host, ..t.pair },
        ..t
    };
    let name = t.pair.host.state().me.name.clone();
    assert_eq!(
        t.refused(release),
        format!(
            "`Release` can't run on {name} yet: the primary folder of `tools` isn't set up there."
        )
    );
    let told = "but `tools` has no primary folder on this computer. Choose one, then it can.";
    assert!(said(&t.pair.host, told));
}
