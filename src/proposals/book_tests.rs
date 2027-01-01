use super::*;
use crate::chain::{self, Chain};
use crate::proposals::{Item, Kind, NewChain, SentItem, State, What};
use uuid::Uuid;

const LAPTOP: InstanceId = Uuid::from_u128(1);
const DESK: InstanceId = Uuid::from_u128(2);
const DAY: i64 = KEEP_DECIDED_MS;

fn received(from: InstanceId, state: State, done_at_ms: Option<i64>) -> Received {
    Received {
        id: Uuid::new_v4(),
        from,
        from_name: "Laptop".into(),
        at_ms: 1_000,
        items: vec![Item {
            options: Default::default(),
            project: Uuid::from_u128(9),
            note: String::new(),
            reason: "For releases.".into(),
            what: What::PullFiles,
            rejection_reason: String::new(),
            state,
            problem: Some("not kept".into()),
        }],
        reply: "Thanks".into(),
        done_at_ms,
    }
}

/// A first transfer gives a project the other computer's id, also while a
/// proposal for it waits, or one of a chain that runs a command of it.
#[test]
fn a_proposal_follows_a_project_that_takes_another_id() {
    let [old, now, other] = [9, 10, 11].map(Uuid::from_u128);
    let step = |project| {
        chain::Item::Step(chain::Step {
            command: Runs::Elsewhere(CommandRef {
                id: Uuid::from_u128(5),
                project: Some(project),
            }),
            when: Default::default(),
            repeat: None,
        })
    };
    let group = chain::Item::Group(chain::Group {
        steps: vec![step(old), step(other)],
        ..Default::default()
    });
    let mut waits = received(LAPTOP, State::Waiting, None);
    waits.items.push(Item {
        project: other,
        what: What::NewChain(NewChain {
            label: "Release".into(),
            description: String::new(),
            steps: Chain {
                steps: vec![step(old), group],
            },
        }),
        ..waits.items[0].clone()
    });
    let mut book = Book::default();
    book.received.push(waits);
    assert!(book.follow_link(old, now));
    let items = &book.received[0].items;
    assert_eq!((items[0].project, items[1].project), (now, other));
    let steps = serde_json::to_string(&items[1].what).unwrap();
    let named = |id: Uuid| steps.matches(&id.to_string()).count();
    assert_eq!((named(old), named(now), named(other)), (0, 2, 1), "{steps}");
    assert!(!book.follow_link(old, now), "nothing names the old one now");
}

fn sent(to: InstanceId, done_at_ms: Option<i64>) -> Sent {
    Sent {
        id: Uuid::new_v4(),
        to,
        to_name: "Desktop".into(),
        at_ms: 1_000,
        items: vec![SentItem {
            kind: Kind::PullFiles,
            project: Uuid::from_u128(9),
            project_name: "Site".into(),
            name: "Pull files".into(),
            command: None,
            rejection_reason: String::new(),
            state: State::Waiting,
        }],
        reply: String::new(),
        heard_at_ms: None,
        done_at_ms,
        gone: false,
        unpaired: false,
    }
}

#[test]
fn a_book_is_kept_and_read_back_without_what_is_only_for_now() {
    let dir = tempfile::tempdir().unwrap();
    let book = Book {
        received: vec![received(LAPTOP, State::Waiting, None)],
        sent: vec![sent(DESK, None)],
    };
    book.save(dir.path()).unwrap();
    let back = Book::load(dir.path());
    assert_eq!(back.sent, book.sent);
    let r = &back.received[0];
    assert_eq!(
        (r.id, r.items[0].reason.as_str()),
        (book.received[0].id, "For releases.")
    );
    assert_eq!(r.items[0].problem, None);
}

#[test]
fn no_file_is_no_proposals() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(Book::load(dir.path()), Book::default());
}

#[test]
fn a_file_that_cant_be_read_starts_anew() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(FILE), b"{ not json").unwrap();
    assert_eq!(Book::load(dir.path()), Book::default());
}

#[test]
fn an_entry_that_cant_be_read_is_left_out_on_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let good = received(LAPTOP, State::Waiting, None);
    let file = serde_json::json!({
        "received": [{ "id": "not an id" }, good],
        "sent": "not a list either"
    });
    std::fs::write(dir.path().join(FILE), file.to_string()).unwrap();
    // A list that isn't one leaves the whole file unread.
    assert_eq!(Book::load(dir.path()), Book::default());
    let file = serde_json::json!({ "received": [{ "id": "not an id" }, good] });
    std::fs::write(dir.path().join(FILE), file.to_string()).unwrap();
    let back = Book::load(dir.path());
    assert_eq!(back.received.len(), 1);
    assert_eq!(back.received[0].id, good.id);
}

#[test]
fn what_was_decided_a_day_ago_or_is_from_a_computer_not_paired_is_forgotten() {
    let now = 3 * DAY;
    let mut book = Book {
        received: vec![
            received(LAPTOP, State::Waiting, None),
            received(LAPTOP, State::Rejected, Some(now - DAY + 1)),
            received(LAPTOP, State::Rejected, Some(now - DAY)),
            received(DESK, State::Waiting, None),
        ],
        sent: vec![
            sent(LAPTOP, Some(now - DAY - 5)),
            sent(LAPTOP, None),
            sent(DESK, None),
        ],
    };
    let kept_received = [book.received[0].id, book.received[1].id];
    let kept_sent = book.sent[1].id;
    assert!(book.forget_old(now, &[LAPTOP]));
    let ids: Vec<ProposalId> = book.received.iter().map(|r| r.id).collect();
    assert_eq!(ids, kept_received);
    assert_eq!(book.sent.len(), 1);
    assert_eq!(book.sent[0].id, kept_sent);
    assert!(!book.forget_old(now, &[LAPTOP]), "nothing more to forget");
}

#[test]
fn a_proposal_is_found_only_with_the_computer_that_made_it() {
    let book = Book {
        received: vec![received(LAPTOP, State::Waiting, None)],
        sent: vec![],
    };
    let id = book.received[0].id;
    assert!(book.received(LAPTOP, id).is_some());
    assert!(book.received(DESK, id).is_none());
    assert_eq!(book.waiting().count(), 1);
}

/// One decided before what is done with was let go of still is.
#[test]
fn a_decided_proposal_read_back_keeps_only_what_is_said_of_it() {
    let dir = tempfile::tempdir().unwrap();
    let book = Book {
        received: vec![received(LAPTOP, State::Rejected, Some(5_000))],
        sent: Vec::new(),
    };
    book.save(dir.path()).unwrap();
    let back = Book::load(dir.path());
    let r = &back.received[0];
    assert_eq!(
        (r.items[0].reason.as_str(), r.done_at_ms),
        ("", Some(5_000))
    );
}
