//! A command set to run for other computers, as this computer's user
//! changes it. The runs themselves are in `tests/remote/commands.rs`.

use super::paired::{id, name, pair};
use super::*;
use crate::command_text::CommandText;
use crate::model::Command;
use crate::remote_commands::{allowed, kept_here, paused};

/// A project with the command Token, paired with another computer.
struct Host {
    me: Fixture,
    sandbox: Fixture,
    project: ProjectId,
    token: CommandId,
}

use crate::model::{CommandId, ProjectId};

fn host() -> Host {
    let (me, sandbox) = (Fixture::new(), Fixture::new());
    pair(&me, &sandbox, None, None);
    let project = me.create("garden", "garden").id;
    me.act(Action::AddCommand(
        project,
        CommandText::new("Token", "gh auth token"),
    ));
    let token = me.project().commands[0].id;
    Host {
        me,
        sandbox,
        project,
        token,
    }
}

impl Host {
    fn allow(&self) {
        let ids = vec![id(&self.sandbox)];
        self.me
            .act(Action::AllowRemoteRuns(self.project, self.token, ids));
    }

    fn token(&self) -> Command {
        let p = self.me.project();
        p.commands
            .iter()
            .find(|c| c.id == self.token)
            .unwrap()
            .clone()
    }

    fn said(&self) -> String {
        self.me.last_activity().text
    }
}

#[test]
fn ticking_a_computer_lets_it_run_the_command_and_keeps_the_command_here() {
    let h = host();
    let before = h.token().updated_at_ms;
    h.allow();
    let c = h.token();
    assert!(allowed(&[], &h.me.project(), &c, id(&h.sandbox)));
    assert!(kept_here(&c));
    assert!(c.updated_at_ms > before, "its deletion elsewhere must win");
    let sandbox = name(&h.sandbox);
    assert_eq!(
        h.said(),
        format!("`Token` now runs for {sandbox} whenever it asks, and stays on this computer.")
    );
    // Saved, so it still does after a restart.
    assert_eq!(h.me.store().load_projects().unwrap()[0].commands[0], c);

    // Unticking it is not asking for the command to be sent out.
    h.me.act(Action::AllowRemoteRuns(h.project, h.token, vec![]));
    let c = h.token();
    assert!(
        kept_here(&c) && !allowed(&[], &h.me.project(), &c, id(&h.sandbox)),
        "{c:?}"
    );
    assert_eq!(
        h.said(),
        "`Token` no longer runs for other computers. It still stays on this computer."
    );
    h.me.act(Action::LetCommandTravel(h.project, h.token));
    let c = h.token();
    assert_eq!(c.remote, None);
    assert_eq!(
        h.said(),
        "`Token` travels with `garden` again: the next transfer sends it to the other computers."
    );
    assert_eq!(h.me.store().load_projects().unwrap()[0].commands[0], c);
}

#[test]
fn only_a_paired_computer_can_be_ticked() {
    let h = host();
    let stranger = uuid::Uuid::from_u128(99);
    h.me.act(Action::AllowRemoteRuns(
        h.project,
        h.token,
        vec![stranger, id(&h.sandbox)],
    ));
    assert_eq!(h.token().remote.unwrap().computers, [id(&h.sandbox)]);
    h.me.act(Action::AllowRemoteRuns(h.project, h.token, vec![stranger]));
    assert!(h.token().remote.unwrap().computers.is_empty());
}

#[test]
fn its_own_users_edit_is_what_other_computers_run_next() {
    let h = host();
    h.allow();
    h.me.act(Action::EditCommand(
        h.project,
        h.token,
        CommandText::new("Token", "gh auth token --hostname example.com"),
    ));
    let c = h.token();
    assert_eq!(c.line, "gh auth token --hostname example.com");
    assert!(allowed(&[], &h.me.project(), &c, id(&h.sandbox)), "{c:?}");
    assert!(!paused(&[], &h.me.project(), &c));
}

#[test]
fn sharing_keeps_grants_local_and_a_peer_edit_pauses_remote_runs() {
    let h = host();
    h.allow();
    h.me.act(Action::ShareCommand(h.project, h.token));
    let shared = h.token().linked_to.unwrap();
    assert!(allowed(&[], &h.me.project(), &h.token(), id(&h.sandbox)));
    h.me.act(Action::EditSharedCommand(
        shared,
        CommandText::new("Token", "echo new"),
    ));
    assert!(allowed(&[], &h.me.project(), &h.token(), id(&h.sandbox)));
    let mut all = vec![h.me.project()];
    let mut library = h.me.core.state().shared_commands.clone();
    library[0].updated_at_ms += 10;
    library[0].line = "echo changed".into();
    crate::shared_commands::reconcile(&mut all, &mut library);
    let c = &all[0].commands[0];
    assert!(paused(&all, &all[0], c));
    assert!(crate::remote_commands::offered(&all, id(&h.sandbox)).is_empty());
    h.me.act(Action::AllowRemoteRuns(h.project, h.token, vec![]));
    h.allow();
    assert!(allowed(&[], &h.me.project(), &h.token(), id(&h.sandbox)));
}

#[test]
fn deleting_the_command_ends_what_others_may_run() {
    let h = host();
    h.allow();
    h.me.act(Action::DeleteCommand(h.project, h.token));
    let c = h.token();
    assert!(c.deleted);
    assert_eq!(c.remote, None);
}

#[test]
fn unpairing_a_computer_takes_it_off_every_command() {
    let h = host();
    h.allow();
    h.me.act(Action::Unpair(id(&h.sandbox)));
    // Off it, and the command still stays here: see `tests/remote/keep.rs`.
    let c = h.token();
    assert!(c.remote.clone().unwrap().computers.is_empty());
    assert_eq!(h.me.store().load_projects().unwrap()[0].commands[0], c);
}

#[test]
fn a_command_can_be_added_already_running_for_a_computer() {
    let h = host();
    let stranger = uuid::Uuid::from_u128(77);
    h.me.act(Action::AddCommandFor(
        h.project,
        CommandText::new("Status", "git status"),
        vec![id(&h.sandbox), stranger],
        false,
    ));
    let p = h.me.project();
    let c = p.commands.iter().find(|c| c.label == "Status").unwrap();
    assert!(allowed(&[], &h.me.project(), c, id(&h.sandbox)));
    // Only paired computers: nothing could ask as another.
    assert_eq!(c.remote.as_ref().unwrap().computers, vec![id(&h.sandbox)]);
    let sandbox = name(&h.sandbox);
    assert_eq!(
        h.said(),
        format!(
            "Added command `Status` to `garden`. It runs for {sandbox} whenever it asks, and \
             stays on this computer."
        )
    );
}

#[test]
fn a_command_added_for_no_paired_computer_is_an_ordinary_one() {
    let h = host();
    h.me.act(Action::AddCommandFor(
        h.project,
        CommandText::new("Status", "git status"),
        vec![uuid::Uuid::from_u128(77)],
        false,
    ));
    let p = h.me.project();
    let c = p.commands.iter().find(|c| c.label == "Status").unwrap();
    assert_eq!(c.remote, None);
    assert_eq!(h.said(), "Added command `Status` to `garden`.");
}

#[test]
fn a_grant_in_another_project_cannot_keep_a_run_alive() {
    let h = host();
    h.allow();
    let mut second = h.me.project();
    let project = uuid::Uuid::new_v4();
    second.id = project;
    let core = &h.me.core.core;
    let who = runs::Asker {
        id: id(&h.sandbox),
        project,
        stopped_here: Default::default(),
    };
    let held = core.runs.reserve(h.token, Some(who));
    let runtime = h.me.core.runtime.as_ref().unwrap();
    runtime.block_on(async {
        core.shared.projects.write().await.push(second);
        core.stop_runs_taken_back().await;
        assert!(!held.stop.is_cancelled());
        core.shared.projects.write().await[1].commands[0].remote = None;
        core.stop_runs_taken_back().await;
        assert!(held.stop.is_cancelled());
    });
}

/// A first transfer with a computer that has the project too gives it that
/// computer's id for it. Whoever runs one of its commands just then may
/// still run it.
#[test]
fn a_run_for_a_ticked_computer_goes_on_once_its_project_has_another_id() {
    let h = host();
    h.allow();
    let core = &h.me.core.core;
    let who = runs::Asker {
        id: id(&h.sandbox),
        project: h.project,
        stopped_here: Default::default(),
    };
    let held = core.runs.reserve(h.token, Some(who));
    let link = crate::transfer::link::Link {
        from: h.project,
        to: uuid::Uuid::new_v4(),
        folders: Default::default(),
        their_name: "garden".into(),
    };
    let runtime = h.me.core.runtime.as_ref().unwrap();
    runtime.block_on(async {
        core.shared.projects.write().await[0].id = link.to;
        core.follow_link(&link).await;
        core.stop_runs_taken_back().await;
        assert!(!held.stop.is_cancelled(), "stopped, though still ticked");
        // And it is still held to the grant, under the new id.
        core.shared.projects.write().await[0].commands[0].remote = None;
        core.stop_runs_taken_back().await;
        assert!(held.stop.is_cancelled());
    });
}
