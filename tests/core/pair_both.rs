//! Two requests to pair at once: one of them waits, in Inbox where its user
//! put it off, while the other goes through.

use crate::core_support::*;
use project_transfer::core::{Action, ActivityKind, AppCore, PairState, PromptState};
use std::time::Duration;

/// `here` asked `there`, which accepts, and `here` confirms the code.
fn go_through(here: &AppCore, there: &AppCore) {
    there.act(Action::AnswerPair(Some(ALL)));
    here.act(Action::ConfirmPairCode(true));
    wait(here, "the pairing", |s| {
        s.pairing
            .as_ref()
            .is_some_and(|p| p.state == PairState::Done)
    });
}

/// Whoever answered first, the two are paired, and nobody is told that a
/// pairing failed or went unanswered.
#[test]
fn of_two_that_ask_each_other_one_request_is_enough() {
    for accepted in [false, true] {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (a, b) = start_pairing(da.path(), db.path());
        if accepted {
            b.act(Action::AnswerPair(Some(ALL)));
            wait(&a, "B's answer", |s| {
                s.pairing.as_ref().is_some_and(|p| p.other_accepted)
            });
        }
        let (b, a) = pairing_between(b, a, ALL);
        go_through(&b, &a);
        wait(&a, "A to show it paired", |s| {
            s.pair_prompt
                .as_ref()
                .is_some_and(|p| p.state == PromptState::Done)
        });
        wait(&b, "A's request to go", |s| s.pair_prompt.is_none());
        wait(&a, "it to go there too", |s| s.pairing.is_none());
        // What is left of it ends on both.
        std::thread::sleep(Duration::from_millis(500));
        for core in [&a, &b] {
            let s = core.state();
            assert_eq!(s.peers.len(), 1);
            let said = s.activity.iter().filter(|l| l.kind != ActivityKind::Info);
            let said: Vec<_> = said.map(|l| &l.text).collect();
            assert!(said.is_empty(), "{said:?}");
        }
        assert!(a.state().pairing.is_none() && b.state().pair_prompt.is_none());
    }
}

#[test]
fn a_third_computer_that_asked_goes_on_waiting() {
    let [da, db, dc] = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let (c, b) = start_pairing(dc.path(), db.path());
    let (b, a) = pairing_between(b, start(da.path()), ALL);
    go_through(&b, &a);
    b.settle();
    let waits = b.state().pair_prompt.clone().expect("it waits");
    assert_eq!(waits.from_id, c.state().me.id);
    assert_eq!(waits.state, PromptState::Asking);
    go_through(&c, &b);
    wait(&b, "both to be paired", |s| s.peers.len() == 2);
}
