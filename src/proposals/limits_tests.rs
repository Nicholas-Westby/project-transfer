use super::*;
use crate::proposals::{Item, State, What};

const LAPTOP: InstanceId = uuid::Uuid::from_u128(1);
const DESK: InstanceId = uuid::Uuid::from_u128(2);
const NOW: i64 = 10 * HOUR_MS;

fn one(from: InstanceId, at_ms: i64, state: State) -> Received {
    Received {
        id: uuid::Uuid::new_v4(),
        from,
        from_name: "Laptop".into(),
        at_ms,
        items: vec![Item {
            options: Default::default(),
            project: uuid::Uuid::nil(),
            note: String::new(),
            reason: String::new(),
            what: What::PullFiles,
            rejection_reason: String::new(),
            state,
            problem: None,
        }],
        reply: String::new(),
        done_at_ms: None,
    }
}

#[test]
fn one_proposal_waits_at_a_time_from_each_computer() {
    assert_eq!(room(&[], LAPTOP, NOW), Ok(()));
    let waits = one(LAPTOP, NOW - 5_000, State::Waiting);
    let id = waits.id;
    let all = vec![waits, one(DESK, NOW, State::Rejected)];
    let later = room(&all, LAPTOP, NOW).unwrap_err();
    assert_eq!(
        later,
        Later::Waiting {
            id,
            retry_after_s: 30
        }
    );
    assert!(
        later
            .reason("Desktop")
            .contains(&format!("GET /v1/proposals/{id}"))
    );
    // Another computer's waiting proposal is no reason to turn this one away.
    assert_eq!(room(&all, DESK, NOW), Ok(()));
}

#[test]
fn a_proposal_partly_decided_still_waits() {
    let mut half = one(LAPTOP, NOW - 5_000, State::Rejected);
    half.items.push(half.items[0].clone());
    half.items[1].state = State::Waiting;
    assert!(matches!(
        room(&[half], LAPTOP, NOW),
        Err(Later::Waiting { .. })
    ));
}

#[test]
fn ten_an_hour_then_one_more_once_the_oldest_is_an_hour_old() {
    let minutes = |m: i64| m * 60 * 1000;
    // Ten in the last hour, the oldest 50 minutes ago.
    let mut all: Vec<Received> = (0..10)
        .map(|n| {
            one(
                LAPTOP,
                NOW - minutes(50) + minutes(n),
                State::Accepted {
                    command: uuid::Uuid::nil(),
                },
            )
        })
        .collect();
    let later = room(&all, LAPTOP, NOW).unwrap_err();
    assert_eq!(later, Later::Hourly { retry_after_s: 600 });
    let why = later.reason("Desktop");
    assert!(why.contains("at most 10 proposals an hour"), "{why}");
    assert!(why.ends_with("Propose again in 10 minutes."), "{why}");
    // One older than an hour doesn't count.
    all[0].at_ms = NOW - minutes(61);
    assert_eq!(room(&all, LAPTOP, NOW), Ok(()));
    assert_eq!(room(&all, DESK, NOW), Ok(()));
}

#[test]
fn the_wait_is_said_in_words_a_person_reads() {
    assert_eq!(in_words(1), "1 second");
    assert_eq!(in_words(40), "40 seconds");
    assert_eq!(in_words(60), "1 minute");
    assert_eq!(in_words(61), "2 minutes");
    assert_eq!(in_words(600), "10 minutes");
}
