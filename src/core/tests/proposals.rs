//! What the core does with a proposal before anyone sees it: one from a
//! computer that isn't paired is turned away, as the gate would have, and
//! what is turned away is logged once a minute at most for each computer.
//! And the sound of one that is taken in.

use super::*;
use crate::model::{Peer, Permissions};
use crate::net::UNPAIRED;
use crate::proposals::{Answer, Proposed, ProposedItem};

fn lint() -> ProposedItem {
    ProposedItem {
        options: Default::default(),
        project: crate::model::ProjectId::new_v4(),
        note: String::new(),
        reason: "So it lints.".into(),
        what: Proposed::New {
            label: "Lint".into(),
            line: "make lint".into(),
            description: String::new(),
            inputs: Vec::new(),
        },
    }
}

fn laptop() -> Peer {
    Peer {
        id: InstanceId::new_v4(),
        name: "Laptop".into(),
        fingerprint: "ab".repeat(48),
        allows: Permissions::default(),
        granted: Permissions::default(),
        last_address: None,
        via: None,
    }
}

fn take(f: &Fixture, from: InstanceId, name: &str) -> Answer {
    let core = f.core.core.clone();
    let name = name.to_string();
    let runtime = f.core.runtime.as_ref().unwrap();
    runtime.block_on(async move { core.take_proposal(from, name, vec![lint()], &[]).await })
}

/// The gate let it in while the computer was paired; unpaired since, it
/// finds no one to wait for.
#[test]
fn a_proposal_from_a_computer_no_longer_paired_is_turned_away() {
    let f = Fixture::new();
    let gone = InstanceId::new_v4();
    let answer = take(&f, gone, "Laptop");
    assert_eq!(
        answer,
        Answer::Off {
            reason: UNPAIRED.into()
        }
    );
    assert!(f.core.state().proposals.is_empty());
}

/// A computer can send as many as it likes that are turned away: the log
/// says so once a minute for each, and how many more came.
#[test]
fn what_is_turned_away_is_logged_once_a_minute_for_each_computer() {
    let f = Fixture::new();
    let (laptop, desk) = (InstanceId::new_v4(), InstanceId::new_v4());
    let text = logged(|| {
        for _ in 0..5 {
            take(&f, laptop, "Laptop");
        }
        take(&f, desk, "Desk");
    });
    let lines = |who: &str| {
        let line = format!("turned away a proposal from {who}");
        text.lines().filter(|l| l.contains(&line)).count()
    };
    assert_eq!((lines("Laptop"), lines("Desk")), (1, 1), "{text}");
}

/// The core says so itself: the window may not draw for hours.
#[test]
fn a_proposal_is_heard_as_it_comes_and_one_turned_away_is_not() {
    use super::paired::{id, name, pair};
    let f = Fixture::new();
    let peer = Fixture::new();
    pair(&f, &peer, None, None);
    let from = id(&peer);
    let mut item = lint();
    item.project = f.create("Garden", "garden").id;
    let send = |item: &ProposedItem| {
        let core = &f.core.core;
        let sent = core.take_proposal(from, name(&peer), vec![item.clone()], &[]);
        f.core.runtime.as_ref().unwrap().block_on(sent)
    };
    assert!(matches!(send(&item), Answer::Taken { .. }));
    assert_eq!(f.core.sounds_played(), 1);
    // Another one while the first waits is one too many.
    assert!(matches!(send(&item), Answer::Later { .. }));
    assert_eq!(f.core.sounds_played(), 1);
}

/// The first transfer with a computer that has the project too gives it
/// that computer's id. What waits for its user then is still for it.
#[test]
fn a_waiting_proposal_stays_with_a_project_that_takes_another_id() {
    use super::paired::{id, name, pair};
    let f = Fixture::new();
    let peer = Fixture::new();
    pair(&f, &peer, None, None);
    let mut item = lint();
    item.project = f.create("Garden", "garden").id;
    let link = crate::transfer::link::Link {
        from: item.project,
        to: uuid::Uuid::new_v4(),
        folders: Default::default(),
        their_name: "Garden".into(),
    };
    let core = &f.core.core;
    f.core.runtime.as_ref().unwrap().block_on(async {
        let sent = core.take_proposal(id(&peer), name(&peer), vec![item], &[]);
        assert!(matches!(sent.await, Answer::Taken { .. }));
        core.shared.projects.write().await[0].id = link.to;
        core.follow_link(&link).await;
    });
    assert_eq!(f.core.state().proposals[0].items[0].project, link.to);
    let kept = std::fs::read_to_string(core.shared.store.root().join("proposals.json"));
    assert!(kept.unwrap().contains(&link.to.to_string()));
}

/// As the lines for what was accepted do. Several go by their kinds.
#[test]
fn the_activity_names_what_was_rejected() {
    use super::paired::{id, name, pair};
    use crate::proposals::{Decide, Decision};
    let f = Fixture::new();
    let peer = Fixture::new();
    pair(&f, &peer, None, None);
    let from = id(&peer);
    let mut one = lint();
    one.project = f.create("Garden", "garden").id;
    let mut two = one.clone();
    if let Proposed::New { label, .. } = &mut two.what {
        *label = "Test".into();
    }
    for (items, said) in [
        (vec![one.clone()], "the new command `Lint`"),
        (vec![one, two], "2 new commands"),
    ] {
        let count = items.len();
        let take = f.core.core.take_proposal(from, name(&peer), items, &[]);
        let Answer::Taken { id } = f.core.runtime.as_ref().unwrap().block_on(take) else {
            panic!("proposal declined")
        };
        f.act(Action::Proposal(Decide {
            from,
            id,
            items: (0..count)
                .map(|at| (at, Decision::Reject(String::new())))
                .collect(),
            reply: String::new(),
        }));
        let s = f.core.state();
        let last = &s.activity.last().unwrap().text;
        let line = format!("Rejected {said}, as proposed by {}.", name(&peer));
        assert_eq!(*last, line);
    }
}

#[test]
fn a_revision_can_keep_a_new_command_here_without_a_remote_grant() {
    use super::paired::{id, name, pair};
    use crate::proposals::{Decide, Decision, Revision, shown};
    use crate::remote_commands;
    let f = Fixture::new();
    let peer = Fixture::new();
    pair(&f, &peer, None, None);
    let from = id(&peer);
    let mut item = lint();
    item.project = f.create("Garden", "garden").id;
    let take = f
        .core
        .core
        .take_proposal(from, name(&peer), vec![item], &[]);
    let Answer::Taken { id } = f.core.runtime.as_ref().unwrap().block_on(take) else {
        panic!("proposal declined")
    };
    let s = f.core.state();
    let before = shown(&s.proposals[0], 0, &s.projects, &[]).unwrap();
    drop(s);
    let mut draft = Revision::new(&before, &Default::default(), false);
    draft.remote = false;
    draft.text.label = "My lint".into();
    draft.text.line = "make check".into();
    draft.text.minimum_s = std::num::NonZeroU32::new(300);
    let decide = |revision: Revision| {
        f.act(Action::Proposal(Decide {
            from,
            id,
            items: vec![(0, Decision::Revise(Box::new(revision)))],
            reply: String::new(),
        }))
    };
    let mut stale = draft.clone();
    stale.base.clear();
    decide(stale);
    assert!(f.project().commands.is_empty());
    assert!(f.core.state().proposals[0].items[0].problem.is_some());
    decide(draft);
    let p = f.project();
    let c = &p.commands[0];
    assert_eq!(c.label, "My lint");
    assert_eq!(c.line, "make check");
    assert_eq!(c.minimum_s, std::num::NonZeroU32::new(300));
    assert!(remote_commands::kept_here(c));
    assert!(!remote_commands::allowed(&[], &p, c, from));
    assert!(f.core.state().proposals.is_empty());
}

#[test]
fn revising_a_linked_change_can_revoke_the_proposer_while_preserving_other_grants() {
    use super::paired::{id, name, pair};
    use crate::command_text::CommandText;
    use crate::proposals::{Decide, Decision, Revision, shown};
    use crate::remote_commands;
    let (f, peer, other) = (Fixture::new(), Fixture::new(), Fixture::new());
    pair(&f, &peer, None, None);
    pair(&f, &other, None, None);
    let project = f.create("Garden", "garden").id;
    let from = id(&peer);
    let grant = id(&other);
    let mut text = CommandText::new("Build", "make");
    let minimum = std::num::NonZeroU32::new(90);
    text.minimum_s = minimum;
    f.act(Action::AddSharedFor(project, text, vec![from, grant], true));
    let command = f.project().commands[0].id;
    let item = ProposedItem {
        options: Default::default(),
        project,
        note: String::new(),
        reason: "Use a release build".into(),
        what: Proposed::Change {
            command,
            label: None,
            line: Some("make release".into()),
            description: None,
            inputs: vec![],
        },
    };
    let take = f
        .core
        .core
        .take_proposal(from, name(&peer), vec![item], &[]);
    let Answer::Taken { id } = f.core.runtime.as_ref().unwrap().block_on(take) else {
        panic!("proposal declined")
    };
    let s = f.core.state();
    let review = shown(&s.proposals[0], 0, &s.projects, &[]).unwrap();
    drop(s);
    let mut draft = Revision::new(&review, &Default::default(), true);
    assert_eq!(draft.text.minimum_s, minimum);
    draft.remote = false;
    draft.text.line = "make release test".into();
    draft.text.local.hidden = true;
    f.act(Action::Proposal(Decide {
        from,
        id,
        items: vec![(0, Decision::Revise(Box::new(draft)))],
        reply: String::new(),
    }));
    let p = f.project();
    let c = &p.commands[0];
    assert_eq!(c.line, "make release test");
    assert_eq!(c.minimum_s, minimum);
    assert!(!remote_commands::allowed(&[], &p, c, from));
    assert!(remote_commands::allowed(&[], &p, c, grant));
    assert!(remote_commands::gated(c) && c.hidden());
    let shared = &f.core.state().shared_commands[0];
    assert_eq!(shared.line, c.line);
    assert!(shared.local.is_some());
}

/// Every paired computer hears the ids of the projects here, so one can
/// list a project as its own without having it. What it is sent then must
/// not pass here for a sign that it has it.
#[test]
fn a_computer_that_only_lists_a_project_is_sent_nothing_that_shows_it_has_it() {
    use crate::proposals::{Between, both_have};
    use crate::protocol::ProjectSummary;
    let f = Fixture::new();
    let laptop = laptop();
    let p = f.create("Garden", "garden");
    let listed = [ProjectSummary {
        id: p.id,
        name: p.name.clone(),
    }];
    let core = f.core.core.clone();
    let runtime = f.core.runtime.as_ref().unwrap();
    let me = core.shared.identity.fingerprint();
    let (asked, there) = (laptop.clone(), listed);
    let sent = runtime.block_on(async move { core.held_there(&asked, &there).await });
    let shows = |asker, asked| both_have(std::slice::from_ref(&p), &sent, Between { asker, asked });
    assert!(shows(&laptop.fingerprint, &me).is_empty(), "{sent:?}");
    // Laptop, if it has the project, knows by it that this computer does.
    assert_eq!(shows(&me, &laptop.fingerprint), [p.id]);
}
