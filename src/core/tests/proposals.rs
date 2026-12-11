//! What the core does with a proposal before anyone sees it: one from a
//! computer that isn't paired is turned away, as the gate would have, and
//! what is turned away is logged once a minute at most for each computer.
//! And the chime, which Mute silences here, whatever the window asks.

use super::*;
use crate::net::UNPAIRED;
use crate::proposals::{Answer, Proposed, ProposedItem};

fn lint() -> ProposedItem {
    ProposedItem {
        project: crate::model::ProjectId::new_v4(),
        note: "So it lints.".into(),
        what: Proposed::New {
            label: "Lint".into(),
            line: "make lint".into(),
            description: String::new(),
            inputs: Vec::new(),
        },
    }
}

fn take(f: &Fixture, from: InstanceId, name: &str) -> Answer {
    let core = f.core.core.clone();
    let name = name.to_string();
    let runtime = f.core.runtime.as_ref().unwrap();
    runtime.block_on(async move { core.take_proposal(from, name, vec![lint()]).await })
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

#[test]
fn mute_silences_the_chime_whatever_the_window_asks() {
    let f = Fixture::new();
    f.act(Action::Chime);
    assert_eq!(f.core.sounds_played(), 1);
    f.act(Action::SetSounds(false));
    f.act(Action::Chime);
    assert_eq!(f.core.sounds_played(), 1, "muted");
    f.act(Action::SetSounds(true));
    f.act(Action::Chime);
    assert_eq!(f.core.sounds_played(), 2);
}
