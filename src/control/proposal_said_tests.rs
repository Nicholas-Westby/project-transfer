use super::*;
use crate::proposals::{Kind, SentItem};
use uuid::Uuid;

fn sent(states: &[State]) -> Sent {
    let names = ["Tag release", "Lint", "API token"];
    let items = states
        .iter()
        .zip(names)
        .map(|(state, name)| SentItem {
            kind: Kind::New,
            project: Uuid::from_u128(9),
            project_name: "garden-planner".into(),
            name: name.into(),
            command: None,
            rejection_reason: String::new(),
            state: *state,
        })
        .collect();
    Sent {
        id: Uuid::from_u128(1),
        to: Uuid::from_u128(2),
        to_name: "Desktop".into(),
        at_ms: 5,
        items,
        reply: String::new(),
        heard_at_ms: None,
        done_at_ms: None,
        gone: false,
        unpaired: false,
    }
}

const MADE: State = State::Accepted {
    command: Uuid::from_u128(7),
};

#[test]
fn a_new_proposal_says_what_happens_next() {
    let s = sent(&[State::Waiting, State::Waiting]);
    let said = taken(&s);
    assert!(
        said.starts_with(
            "Desktop's user now sees the 2 proposed items and accepts or rejects each. \
             Nothing changes there until they do"
        ),
        "{said}"
    );
    assert!(said.contains("GET /v1/proposals/00000000-0000-0000-0000-000000000001 says"));
    assert!(
        taken(&sent(&[State::Waiting]))
            .contains("sees what was proposed and accepts or rejects it.")
    );
}

#[test]
fn a_waiting_proposal_says_to_ask_again_later() {
    let s = sent(&[State::Waiting, State::Waiting]);
    assert_eq!(
        stdout(&s),
        "Desktop's user hasn't decided yet: `Tag release` and `Lint` are waiting. Ask again \
         in a while; once every 30 seconds is plenty."
    );
    let a = answer(&s, None);
    assert_eq!(
        (a["state"].as_str(), a["asked_now"].as_bool()),
        (Some("waiting"), Some(true))
    );
    assert_eq!(a["ask_again_seconds"], 30);
    assert_eq!(a["items"][1]["name"], "Lint");
    assert_eq!(a["items"][1]["state"], "waiting");
    assert_eq!(a["items"][1]["kind"], "new");
}

#[test]
fn a_decided_proposal_names_what_was_accepted_and_rejected() {
    let mut s = sent(&[MADE, State::Rejected, State::Waiting]);
    s.reply = "Lint runs in CI already.".into();
    assert_eq!(
        stdout(&s),
        "Desktop's user accepted `Tag release` and rejected `Lint`. They replied: \"Lint runs \
         in CI already.\" `API token` is still waiting for them. Ask again in a while; once \
         every 30 seconds is plenty. Check GET /v1/commands?command=<its name> for current \
         access and revisions."
    );
    let a = answer(&s, None);
    assert_eq!(a["items"][0]["state"], "accepted");
    assert_eq!(a["reply"], "Lint runs in CI already.");
    assert_eq!(
        decided(&s),
        "Desktop's user accepted `Tag release` and rejected `Lint`, which a program on this \
         computer proposed. They replied: \u{201c}Lint runs in CI already.\u{201d}"
    );
}

#[test]
fn every_sentence_begins_with_a_capital() {
    for (state, says) in [
        (State::Waiting, "The new project `Lint` is still waiting"),
        (State::Withdrawn, "The new project `Lint` was withdrawn"),
        (State::TurnedAway, "The new project `Lint` was turned away"),
    ] {
        let mut s = sent(&[State::Rejected, state]);
        s.items[0].rejection_reason = "We tag by hand.".into();
        s.items[1].kind = Kind::CreateProject;
        let said = stdout(&s);
        assert!(said.contains(says), "{said}");
    }
}

#[test]
fn an_answer_from_what_was_heard_last_says_so() {
    let s = sent(&[State::Waiting]);
    let a = answer(&s, Some("Desktop can't be reached"));
    assert_eq!(a["asked_now"], false);
    assert_eq!(a["unreachable"], "Desktop can't be reached");
    let said = a["stdout"].as_str().unwrap();
    assert!(
        said.starts_with(
            "Desktop couldn't be asked just now, so this is what it said last; `unreachable` \
             says why. Desktop's user hasn't decided yet"
        ),
        "{said}"
    );
}

#[test]
fn withdrawn_and_forgotten_proposals_say_so() {
    let s = sent(&[MADE, State::Withdrawn]);
    let said = stdout(&s);
    assert!(
        said.contains("`Lint` was withdrawn before Desktop's user decided."),
        "{said}"
    );
    assert_eq!(s.word(), "decided");
    let mut gone = sent(&[State::Waiting]);
    gone.gone = true;
    assert!(stdout(&gone).starts_with("Desktop no longer knows this proposal"));
    assert!(answer(&gone, None).get("ask_again_seconds").is_none());
}

#[test]
fn a_proposal_turned_away_says_why_and_what_to_do() {
    let s = sent(&[MADE, State::TurnedAway]);
    let said = stdout(&s);
    assert!(
        said.contains(
            "`Lint` was turned away: Desktop's user turned off \"Let paired computers propose \
             commands\" while it waited. Ask them to turn it on, then propose again."
        ),
        "{said}"
    );
    assert_eq!(s.word(), "decided");
    let all = sent(&[State::TurnedAway, State::TurnedAway]);
    assert_eq!(all.word(), "turned_away");
    assert_eq!(answer(&all, None)["items"][0]["state"], "turned_away");
    assert_eq!(
        decided(&all),
        "Desktop's user turned off proposals, so `Tag release` and `Lint`, which a program \
         on this computer proposed, were turned away."
    );
}

#[test]
fn a_proposal_to_a_computer_that_unpaired_this_one_says_so() {
    let mut s = sent(&[State::Waiting]);
    (s.gone, s.unpaired) = (true, true);
    assert!(!s.waiting(), "nothing more to ask");
    assert_eq!(
        stdout(&s),
        "Desktop is no longer paired with this computer, so nothing of this proposal waits \
         there, and this computer stopped asking about it. Pair the two computers again \
         before proposing to it."
    );
}

#[test]
fn a_429_says_when_to_try_again_in_its_header_too() {
    let id = Uuid::from_u128(1);
    let reply = later("Wait.", 90, Some(id));
    assert_eq!((reply.status, reply.retry_after), (429, Some(90)));
    let body: Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(body["retry_after_seconds"], 90);
    assert_eq!(body["waiting_proposal"], id.to_string());
}

/// "deleting `List beds`, `Prune` and `Pull files`" read as three deletions.
#[test]
fn only_what_was_deleted_reads_as_deleted() {
    let accepted = MADE;
    let mut s = sent(&[accepted, accepted, State::Rejected]);
    s.items[0].kind = Kind::Delete;
    assert!(
        stdout(&s).starts_with(
            "Desktop's user accepted `Lint` and the deletion of `Tag release` and rejected \
             `API token`."
        ),
        "{}",
        stdout(&s)
    );
    let mut s = sent(&[State::Rejected, State::Rejected, accepted]);
    s.items[0].kind = Kind::Delete;
    assert!(
        stdout(&s).starts_with(
            "Desktop's user accepted `API token` and rejected `Lint` and the deletion of `Tag \
             release`."
        ),
        "{}",
        stdout(&s)
    );
}
