use super::*;
use crate::proposals::{Item, State, What};
use uuid::Uuid;

const ID: ProposalId = Uuid::from_u128(5);

fn proposal(states: &[State]) -> Received {
    let item = |state: &State| Item {
        options: Default::default(),
        project: Uuid::from_u128(9),
        note: String::new(),
        reason: String::new(),
        what: What::PullFiles,
        rejection_reason: String::new(),
        state: *state,
        problem: None,
    };
    Received {
        id: ID,
        from: Uuid::from_u128(2),
        from_name: "Laptop".into(),
        at_ms: 0,
        items: states.iter().map(item).collect(),
        reply: String::new(),
        done_at_ms: None,
    }
}

const ACCEPTED: State = State::Accepted {
    command: Uuid::from_u128(7),
};

#[test]
fn an_item_settles_a_second_after_it_shows_and_again_after_it_changes() {
    let mut seen = Seen::default();
    let mut at = |item, what, now| seen.settled(item, what, now, true);
    assert_eq!(at((ID, 0), 1, 10.0), Err(Some(1.0)));
    assert!(at((ID, 0), 1, 10.5).is_err());
    assert_eq!(at((ID, 0), 1, 11.0), Ok(()));
    // What it shows changed: a second from then.
    assert_eq!(at((ID, 0), 2, 12.0), Err(Some(1.0)));
    assert_eq!(at((ID, 0), 2, 13.0), Ok(()));
    // Each item on its own, and each proposal.
    assert!(at((ID, 1), 2, 13.0).is_err());
    assert!(at((Uuid::from_u128(6), 0), 2, 13.0).is_err());
}

/// The sheet can be scrolled past an item that just opened.
#[test]
fn only_the_time_an_item_is_in_sight_counts() {
    let mut seen = Seen::default();
    let mut at = |what, now, in_sight| seen.settled((ID, 0), what, now, in_sight);
    assert_eq!(at(1, 10.0, false), Err(None));
    assert_eq!(at(1, 15.0, false), Err(None));
    assert_eq!(at(1, 15.0, true), Err(Some(1.0)));
    // Out of sight before its second is over: it starts again.
    assert_eq!(at(1, 15.9, false), Err(None));
    assert_eq!(at(1, 16.5, true), Err(Some(1.0)));
    assert_eq!(at(1, 17.5, true), Ok(()));
    // It has shown then, until it changes.
    assert_eq!(at(1, 18.0, false), Ok(()));
    assert_eq!(at(2, 18.0, false), Err(None));
}

#[test]
fn once_an_item_shows_decided_the_keyboard_goes_to_the_next_that_waits() {
    let mut seen = Seen::default();
    let name = |at: usize| format!("item {at}");
    let waits = proposal(&[State::Waiting; 4]);
    let decided = After::new(&waits, Some(1));
    seen.after = Some(decided.clone());
    // On its way: nothing yet.
    seen.moved_on(&waits, name);
    assert_eq!((&seen.after, seen.focus), (&Some(decided), None));
    let p = proposal(&[State::Waiting, State::Rejected, ACCEPTED, State::Waiting]);
    seen.moved_on(&p, name);
    assert_eq!((&seen.after, seen.focus), (&None, Some((ID, 3))));
    assert_eq!(
        seen.said,
        Some((ID, "You rejected item 1. 2 items still wait.".into()))
    );
    // The last one before it, once none after it waits.
    seen.after = Some(After::new(&p, Some(3)));
    let p = proposal(&[State::Waiting, State::Rejected, ACCEPTED, ACCEPTED]);
    seen.moved_on(&p, name);
    assert_eq!(seen.focus, Some((ID, 0)));
    assert_eq!(
        seen.said,
        Some((ID, "You accepted item 3. 1 item still waits.".into()))
    );
}

#[test]
fn a_decision_that_came_back_with_a_problem_leaves_the_keyboard_where_it_is() {
    let mut p = proposal(&[State::Waiting, State::Waiting]);
    let mut seen = Seen {
        after: Some(After::new(&p, Some(0))),
        ..Seen::default()
    };
    p.items[0].problem = Some("This changed since it showed.".into());
    seen.moved_on(&p, |at| format!("item {at}"));
    assert_eq!((seen.after, seen.focus, seen.said), (None, None, None));
}

#[test]
fn what_is_kept_goes_with_the_proposal() {
    let mut seen = Seen::default();
    seen.later.insert(ID);
    seen.reply.insert(ID, "Thanks".into());
    seen.after = Some(After::new(&proposal(&[State::Waiting]), Some(0)));
    let _ = seen.settled((ID, 0), 1, 0.0, true);
    seen.keep(&[proposal(&[State::Waiting])]);
    assert!(seen.later.contains(&ID) && seen.after.is_some());
    seen.keep(&[]);
    assert!(seen.later.is_empty() && seen.reply.is_empty() && seen.after.is_none());
    let again = seen.settled((ID, 0), 1, 5.0, true);
    assert_eq!(again, Err(Some(1.0)), "shows anew");
}
