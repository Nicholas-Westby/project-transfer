//! Pull files, the built-in command, as this computer's user adds it to a
//! project and changes who may pull. The pulls are in `tests/pull_files.rs`.

use super::paired::{id, name, pair};
use super::*;
use crate::command_text::CommandText;
use crate::model::{Command, ProjectId};
use crate::remote_commands::{PULL_FILES, allowed, builtin, kept_here, may_pull};

/// A project on a computer paired with a sandbox and a laptop.
struct Host {
    me: Fixture,
    sandbox: Fixture,
    laptop: Fixture,
    project: ProjectId,
}

fn host() -> Host {
    let (me, sandbox, laptop) = (Fixture::new(), Fixture::new(), Fixture::new());
    pair(&me, &sandbox, None, None);
    pair(&me, &laptop, None, None);
    let project = me.create("garden", "garden").id;
    Host {
        me,
        sandbox,
        laptop,
        project,
    }
}

impl Host {
    fn let_pull(&self, who: &[&Fixture]) {
        let ids = who.iter().map(|f| id(f)).collect();
        self.me.act(Action::LetPullFiles(self.project, ids));
    }

    fn live(&self) -> Vec<Command> {
        let all = self.me.project().commands;
        all.into_iter().filter(|c| !c.deleted).collect()
    }

    fn said(&self) -> String {
        self.me.last_activity().text
    }
}

#[test]
fn ticking_a_computer_adds_the_command_and_lets_it_pull() {
    let h = host();
    h.let_pull(&[&h.sandbox]);
    let live = h.live();
    assert_eq!(live.len(), 1);
    let c = &live[0];
    assert_eq!(builtin(c), Some(PULL_FILES));
    assert_eq!((c.label.as_str(), c.line.as_str()), ("Pull files", ""));
    assert!(
        kept_here(c)
            && allowed(&[], &h.me.project(), c, id(&h.sandbox))
            && !allowed(&[], &h.me.project(), c, id(&h.laptop))
    );
    assert_eq!(
        h.said(),
        format!(
            "Added `Pull files` to `garden`. {} can copy its files from this computer whenever \
             it asks.",
            name(&h.sandbox)
        )
    );
    // Saved, so it still may after a restart.
    let stored = h.me.store().load_projects().unwrap();
    assert!(may_pull(&stored, h.project, id(&h.sandbox)));
}

#[test]
fn several_ticked_at_once_are_named_together() {
    let h = host();
    h.let_pull(&[&h.sandbox, &h.laptop]);
    let said = h.said();
    assert!(
        said.starts_with("Added `Pull files` to `garden`. "),
        "{said}"
    );
    assert!(
        said.ends_with(" can copy its files from this computer whenever they ask."),
        "{said}"
    );
}

/// The two that `pair` lets push and pull every project aren't held up by it.
#[test]
fn approval_is_promised_only_for_those_it_holds_up() {
    let h = host();
    let grant = |f: &[&Fixture]| FileGrant {
        computers: f.iter().map(|f| id(f)).collect(),
        gated: true,
        ..Default::default()
    };
    let both = [&h.sandbox, &h.laptop];
    let may = |f: &Fixture, pull| {
        let mut peers = h.me.core.core.shared.peers.blocking_write();
        let peer = peers.iter_mut().find(|p| p.id == id(f)).unwrap();
        peer.allows.may_pull_from_me = pull;
    };
    let (sandbox, laptop) = (name(&h.sandbox), name(&h.laptop));
    let anyway = "can pull from this computer anyway, without your approval.";

    h.me.act(Action::ConfigureFiles(h.project, false, grant(&both[..1])));
    assert_eq!(
        h.said(),
        format!("Saved `Pull files` for `garden`. {sandbox} {anyway}")
    );
    may(&h.laptop, false);
    h.me.act(Action::ConfigureFiles(h.project, false, grant(&both)));
    let waits = "needs your approval.";
    assert_eq!(
        h.said(),
        format!("Each use of `Pull files` in `garden` by {laptop} {waits} {sandbox} {anyway}")
    );
    may(&h.sandbox, false);
    h.me.act(Action::ConfigureFiles(h.project, false, grant(&both[..1])));
    assert_eq!(
        h.said(),
        format!("Each use of `Pull files` in `garden` by {sandbox} {waits}")
    );
}

#[test]
fn ticking_others_changes_the_one_command_the_project_has() {
    let h = host();
    h.let_pull(&[&h.sandbox]);
    let first = h.live()[0].id;
    h.let_pull(&[&h.laptop, &h.sandbox]);
    let live = h.live();
    assert_eq!(live.len(), 1, "a project has it once");
    assert_eq!(live[0].id, first);
    assert!(
        allowed(&[], &h.me.project(), &live[0], id(&h.laptop))
            && allowed(&[], &h.me.project(), &live[0], id(&h.sandbox))
    );
    assert!(h.said().starts_with("`Pull files` of `garden` is now for "));
    assert!(
        h.said()
            .ends_with(", which can copy its files from this computer whenever they ask.")
    );

    // With nobody ticked it stays, for nobody.
    h.let_pull(&[]);
    let live = h.live();
    assert_eq!(live.len(), 1);
    assert_eq!(builtin(&live[0]), Some(PULL_FILES));
    assert!(!allowed(&[], &h.me.project(), &live[0], id(&h.sandbox)));
    assert_eq!(
        h.said(),
        "No computer copies the files of `garden` from this one through `Pull files` any more."
    );
}

#[test]
fn nothing_is_added_for_nobody_or_for_a_computer_that_is_not_paired() {
    let h = host();
    h.let_pull(&[]);
    assert!(h.live().is_empty());
    assert_eq!(
        h.said(),
        "Tick a paired computer to let it pull this project's files from this one."
    );
    h.me.act(Action::LetPullFiles(h.project, vec![uuid::Uuid::new_v4()]));
    assert!(h.live().is_empty());
}

#[test]
fn deleting_it_ends_the_pulls_and_a_new_one_can_be_added() {
    let h = host();
    h.let_pull(&[&h.sandbox]);
    let first = h.live()[0].id;
    h.me.act(Action::DeleteCommand(h.project, first));
    assert!(h.live().is_empty());
    assert!(!may_pull(&[h.me.project()], h.project, id(&h.sandbox)));
    assert_eq!(h.said(), "Deleted command `Pull files`.");
    h.let_pull(&[&h.sandbox]);
    assert_eq!(h.live().len(), 1);
    assert_ne!(h.live()[0].id, first);
}

#[test]
fn it_has_no_text_to_edit_share_run_or_send_out() {
    let h = host();
    h.let_pull(&[&h.sandbox]);
    let before = h.live()[0].clone();
    let c = before.id;
    h.me.act(Action::EditCommand(
        h.project,
        c,
        CommandText::new("Pull files", "rm -rf ."),
    ));
    assert_eq!(
        h.said(),
        "`Pull files` is built in and has no text to change. Its Edit says who may pull."
    );
    h.me.act(Action::ShareCommand(h.project, c));
    assert_eq!(
        h.said(),
        "`Pull files` is built in and stays on this computer, so it can't be shared."
    );
    h.me.act(Action::LetCommandTravel(h.project, c));
    assert_eq!(
        h.said(),
        "`Pull files` is built in and stays on this computer. Delete it to end the pulls."
    );
    h.me.act(Action::RunCommand(
        h.project,
        c,
        None,
        Vec::new(),
        Vec::new(),
    ));
    assert_eq!(
        h.said(),
        "`Pull files` runs nothing on this computer. It copies this project's files from \
         this computer to the ones ticked for it, when they ask."
    );
    assert_eq!(h.live(), [before]);
    assert!(h.me.core.state().command_runs.is_empty());
}

#[test]
fn unpairing_a_computer_takes_it_off() {
    let h = host();
    h.let_pull(&[&h.sandbox, &h.laptop]);
    h.me.act(Action::Unpair(id(&h.sandbox)));
    let c = &h.live()[0];
    assert!(
        !allowed(&[], &h.me.project(), c, id(&h.sandbox))
            && allowed(&[], &h.me.project(), c, id(&h.laptop))
    );
}
