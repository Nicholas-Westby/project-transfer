//! A chain that paired computers may run, as this computer's user saves it
//! and edits the commands in it. The runs are in `tests/remote/chains.rs`.

use super::chains::{edit_of, setup};
use super::paired::{id, name, pair};
use super::*;
use crate::chain::testing::{chain, group, step};
use crate::command_text::CommandText;
use crate::model::{Command, CommandId, Project};
use crate::remote_commands::{allowed, kept_here, offered, paused};

/// A project with `Task 0` and `Task 1`, and a chain of the two that the
/// sandbox may run.
struct Host {
    me: Fixture,
    sandbox: Fixture,
    release: CommandId,
}

fn host() -> Host {
    let (me, p) = setup(&["echo build", "echo deploy"]);
    let sandbox = Fixture::new();
    pair(&me, &sandbox, None, None);
    let steps = chain([
        step(p.commands[0].id),
        group("Ship", [step(p.commands[1].id)]),
    ]);
    let mut edit = edit_of(&p, None, steps);
    edit.name = "Release".into();
    edit.computers = vec![id(&sandbox)];
    me.act(Action::SaveChain(edit.into()));
    let release = me.project().commands[2].id;
    Host {
        me,
        sandbox,
        release,
    }
}

impl Host {
    fn project(&self) -> Project {
        self.me.project()
    }

    fn chain(&self) -> Command {
        let commands = self.project().commands;
        commands.into_iter().find(|c| c.id == self.release).unwrap()
    }

    fn said(&self) -> String {
        self.me.last_activity().text
    }

    fn runs_for_sandbox(&self) -> bool {
        allowed(&[], &self.project(), &self.chain(), id(&self.sandbox))
    }
}

#[test]
fn a_chain_is_offered_to_the_computers_ticked_with_all_it_runs() {
    let h = host();
    let sandbox = name(&h.sandbox);
    assert_eq!(
        h.said(),
        format!(
            "Saved chain `Release` in `Garden`. It runs for {sandbox} whenever it asks, and stays \
             on this computer."
        )
    );
    assert!(h.runs_for_sandbox() && kept_here(&h.chain()));
    let all = h.me.store().load_projects().unwrap();
    let offer = offered(&all, id(&h.sandbox));
    // The chain alone: its commands are no more the sandbox's to run on
    // their own than they were.
    assert_eq!(offer.len(), 1);
    assert_eq!(
        (offer[0].label.as_str(), offer[0].line.as_str()),
        ("Release", "")
    );
    let outline = offer[0].chain.as_ref().unwrap();
    let steps: Vec<(String, &str)> = outline
        .chain
        .numbered()
        .into_iter()
        .map(|(n, s)| (n, s.command.line.as_str()))
        .collect();
    assert_eq!(
        steps,
        [("1".into(), "echo build"), ("2.1".into(), "echo deploy")]
    );
    assert!(offered(&all, uuid::Uuid::from_u128(99)).is_empty());
}

#[test]
fn only_paired_computers_run_a_chain_and_none_once_unpaired() {
    let h = host();
    let p = h.project();
    let mut edit = edit_of(&p, Some(h.release), h.chain().chain.unwrap());
    edit.computers = vec![uuid::Uuid::from_u128(99)];
    h.me.act(Action::SaveChain(edit.clone().into()));
    assert_eq!(h.chain().remote, None);
    edit.computers = vec![id(&h.sandbox)];
    h.me.act(Action::SaveChain(edit.into()));
    assert!(h.runs_for_sandbox());
    h.me.act(Action::Unpair(id(&h.sandbox)));
    assert!(!h.runs_for_sandbox());
}

/// Its user's own edit is what runs next, for other computers too, and the
/// answer to the edit says so.
#[test]
fn an_edit_here_of_a_command_goes_into_the_chains_others_run() {
    let h = host();
    let deploy = h.project().commands[1].id;
    h.me.act(Action::EditCommand(
        h.project().id,
        deploy,
        CommandText::new("Deploy", "echo deploy --quick"),
    ));
    assert_eq!(
        h.said(),
        "Saved command `Deploy`. The chain `Release`, which other computers run, runs it as it \
         is now."
    );
    assert!(h.runs_for_sandbox());
    let all = h.me.store().load_projects().unwrap();
    let offer = offered(&all, id(&h.sandbox));
    let outline = offer[0].chain.as_ref().unwrap();
    let line = &outline.chain.numbered()[1].1.command.line;
    assert_eq!(line, "echo deploy --quick");
}

/// Transfers merge commands by id within a project. Editing a copy in
/// another project must not approve a change the user hasn't seen here.
#[test]
fn editing_a_copy_in_another_project_leaves_a_paused_chain_paused() {
    let h = host();
    let mut other = h.project();
    other.name = "Other".into();
    other.id = uuid::Uuid::new_v4();
    other.commands.truncate(1);
    let (project, cmd) = (other.id, other.commands[0].id);
    let line = "echo changed";
    {
        let mut all = h.me.core.core.shared.projects.blocking_write();
        all[0].commands[0].line = line.into();
        assert!(paused(&all, &all[0], &all[0].commands[2]));
        all.push(other);
    }
    h.me.act(Action::EditCommand(
        project,
        cmd,
        CommandText::new("Build", line),
    ));
    let all = h.me.store().load_projects().unwrap();
    assert!(paused(&all, &all[0], &all[0].commands[2]));
    assert_eq!(h.said(), "Saved command `Build`.");
}

/// Editing the shared command reaches the project's linked command too.
#[test]
fn an_edit_here_of_a_shared_command_goes_into_the_chains_others_run() {
    let h = host();
    let p = h.project();
    h.me.act(Action::ShareCommand(p.id, p.commands[1].id));
    assert!(h.runs_for_sandbox(), "{}", h.said());
    let linked = h.project().commands[1].linked_to.expect("it was shared");
    h.me.act(Action::EditSharedCommand(
        linked,
        CommandText::new("Deploy", "echo deploy --quick"),
    ));
    assert!(
        h.said()
            .ends_with(" The chain `Release`, which other computers run, runs it as it is now."),
        "{}",
        h.said()
    );
    assert_eq!(h.project().commands[1].line, "echo deploy --quick");
    assert!(h.runs_for_sandbox());
}

/// Changed some other way, such as by a transfer, it waits for its user,
/// also when they save the chain from a sheet that showed the old text.
#[test]
fn a_text_its_user_did_not_see_holds_the_chain_back() {
    let h = host();
    let p = h.project();
    let before = edit_of(&p, Some(h.release), h.chain().chain.unwrap());
    let mut changed = h.me.store().load_projects().unwrap();
    changed[0].commands[1].line = "echo from elsewhere".into();
    assert!(paused(&changed, &changed[0], &changed[0].commands[2]));
    assert!(offered(&changed, id(&h.sandbox)).is_empty());

    h.me.act(Action::EditCommand(
        p.id,
        p.commands[1].id,
        CommandText::new("Deploy", "echo deploy --quick"),
    ));
    let mut stale = before;
    stale.computers = vec![id(&h.sandbox)];
    h.me.act(Action::SaveChain(stale.into()));
    assert_eq!(
        h.said(),
        "Saved chain `Test chain` in `Garden`. `Deploy` changed while you edited it, so no \
         other computer can run it yet. Open Edit, look the chain over and save it again."
    );
    assert!(!h.runs_for_sandbox());
}

#[test]
fn a_chain_whose_command_is_deleted_runs_for_nobody() {
    let h = host();
    let p = h.project();
    h.me.act(Action::DeleteCommand(p.id, p.commands[1].id));
    assert!(!h.runs_for_sandbox());
    let all = h.me.store().load_projects().unwrap();
    assert!(offered(&all, id(&h.sandbox)).is_empty());
}

#[test]
fn accepting_a_chain_deletion_stops_a_local_run_between_steps() {
    use super::chains::{done, run};
    use crate::chain::{Args, Until};
    use crate::proposals::{Answer, Decide, Decision, Proposed, ProposedItem, shown};

    let h = host();
    let f = &h.me;
    let p = h.project();
    let from = id(&h.sandbox);
    let mut again = step(p.commands[0].id).times(Until::Count, 2);
    again.repeat_mut().as_mut().unwrap().wait_s = 3600;
    let mut edit = edit_of(&p, Some(h.release), chain([again]));
    edit.computers = vec![from];
    f.act(Action::SaveChain(edit.into()));
    f.act(run(&h.project(), &h.chain(), vec![Args::default()]));
    wait_until(&f.core, "the wait", |s| {
        s.command_runs[&h.release]
            .at
            .as_deref()
            .is_some_and(|at| at.starts_with("Waiting"))
    });
    let item = ProposedItem {
        options: Default::default(),
        project: p.id,
        note: String::new(),
        reason: "Retire this chain.".into(),
        what: Proposed::Delete { command: h.release },
    };
    let runtime = f.core.runtime.as_ref().unwrap();
    let take = f
        .core
        .core
        .take_proposal(from, name(&h.sandbox), vec![item], &[]);
    let Answer::Taken { id } = runtime.block_on(take) else {
        panic!("the chain was offered")
    };
    let shown = {
        let s = f.core.state();
        shown(&s.proposals[0], 0, &s.projects, &[]).unwrap().hash
    };
    f.act(Action::Proposal(Decide {
        from,
        id,
        items: vec![(0, Decision::Accept { shown })],
        reply: String::new(),
    }));
    assert!(h.chain().deleted);
    assert_eq!(done(f, h.release), RunStatus::Exited(None));
}

/// Its own editor is where a chain's computers are ticked: there its user
/// sees what else it lets them run.
#[test]
fn a_chain_is_not_ticked_like_a_command() {
    let h = host();
    let p = h.project();
    h.me.act(Action::AllowRemoteRuns(p.id, h.release, vec![]));
    assert_eq!(
        h.said(),
        "`Release` is a chain. Its own editor says what it runs, and for whom."
    );
    assert!(h.runs_for_sandbox());
}

#[path = "chain_library.rs"]
mod library;
