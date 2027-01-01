use super::*;
use crate::proposals::{Item, What};
use uuid::Uuid;

fn proposal(n: u128, states: &[State]) -> Received {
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
        id: Uuid::from_u128(n),
        from: Uuid::from_u128(2),
        from_name: "Laptop".into(),
        at_ms: 5,
        items: states.iter().map(item).collect(),
        reply: String::new(),
        done_at_ms: None,
    }
}

fn ended(n: u128, how: How) -> Ended {
    Ended {
        id: Uuid::from_u128(n),
        how,
        too_late: false,
    }
}

#[test]
fn each_that_stops_waiting_is_noted_with_how() {
    let waits = [State::Waiting, State::Waiting];
    let before: Vec<Received> = (1..=5).map(|n| proposal(n, &waits)).collect();
    let command = Uuid::from_u128(7);
    let book = Book {
        received: vec![
            proposal(1, &[State::Accepted { command }, State::Rejected]),
            proposal(2, &[State::Rejected, State::Withdrawn]),
            proposal(3, &[State::TurnedAway, State::TurnedAway]),
            proposal(5, &[State::Rejected, State::Waiting]),
        ],
        sent: Vec::new(),
    };
    let mut noted = Vec::new();
    note(&mut noted, &before, &book);
    assert_eq!(
        noted,
        vec![
            ended(1, How::Decided),
            ended(2, How::Withdrawn),
            ended(3, How::TurnedAway),
            ended(4, How::Unpaired),
        ]
    );
    // Noted once: what waited no longer is not noted again.
    note(&mut noted, &[], &book);
    assert_eq!(noted.len(), 4);
}

/// A decision that reaches a proposal after it ended saved nothing.
#[test]
fn a_decision_that_comes_too_late_is_noted() {
    let mut noted = vec![ended(1, How::Decided), ended(2, How::Withdrawn)];
    too_late(&mut noted, Uuid::from_u128(2), How::Withdrawn);
    assert!(noted[1].too_late && !noted[0].too_late);
    too_late(&mut noted, Uuid::from_u128(9), How::Unpaired);
    let last = Ended {
        too_late: true,
        ..ended(9, How::Unpaired)
    };
    assert_eq!(noted.last(), Some(&last));
}

#[test]
fn the_window_hears_of_the_last_few() {
    let waits = [State::Waiting];
    let before: Vec<Received> = (1..=30).map(|n| proposal(n, &waits)).collect();
    let mut noted = Vec::new();
    note(&mut noted, &before, &Book::default());
    assert_eq!(noted.len(), KEPT);
    assert_eq!(noted[0].id, Uuid::from_u128(31 - KEPT as u128));
}
