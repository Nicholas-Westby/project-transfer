//! Asking paired computers what they run for this one.

use super::paired::*;
use super::*;

const LEFT_ALONE: &str = "It didn't answer a moment ago, so it wasn't asked again.";

/// Who didn't answer, each with why.
fn silent(f: &Fixture, quickly: bool) -> Vec<(InstanceId, String)> {
    let core = f.core.core.clone();
    let runtime = f.core.runtime.as_ref().unwrap();
    let silent = runtime.block_on(async move { core.ask_around(quickly).await });
    silent.into_iter().map(|s| (s.id, s.reason)).collect()
}

/// A run by name asks every computer first. One that is switched off
/// would hold each such run up for as long as it is given to answer.
#[test]
fn a_computer_that_did_not_answer_is_left_alone_by_the_runs_that_follow() {
    let [me, laptop, desktop] = [(); 3].map(|_| Fixture::new());
    pair(&me, &laptop, Some(closed_port()), None);
    for (on, other) in [(&me, &desktop), (&desktop, &me)] {
        pair(on, other, Some(at(other)), None);
    }
    let first = silent(&me, true);
    assert_eq!(first.len(), 1, "the desktop answers");
    assert_eq!(first[0].0, id(&laptop));
    assert_ne!(first[0].1, LEFT_ALONE, "it was asked this once");

    assert_eq!(silent(&me, true), [(id(&laptop), LEFT_ALONE.to_string())]);
    // The list is of what there is now, so it asks every time.
    let listing = silent(&me, false);
    assert_eq!(listing.len(), 1);
    assert_ne!(listing[0].1, LEFT_ALONE);
}

/// Anything it answers shows it is back, a poll or a run included.
#[test]
fn a_computer_that_answers_again_is_asked_like_any_other() {
    let [me, laptop] = [(); 2].map(|_| Fixture::new());
    pair(&me, &laptop, Some(closed_port()), None);
    assert_eq!(silent(&me, true).len(), 1);
    for (on, other) in [(&me, &laptop), (&laptop, &me)] {
        pair(on, other, Some(at(other)), None);
    }
    me.core.core.offers(id(&laptop), Some(vec![]));
    assert_eq!(silent(&me, true), [], "it was left alone still");
}

/// One that stays off is asked once in a while, not every time from then on.
#[test]
fn a_computer_still_silent_when_asked_again_is_left_alone_anew() {
    let silences = crate::core::remote_offers::Silences::default();
    let laptop = uuid::Uuid::from_u128(1);
    let start = Instant::now();
    let after = |seconds| start + Duration::from_secs(seconds);
    assert!(!silences.left_alone(laptop, start));
    silences.note(laptop, start);
    assert!(silences.left_alone(laptop, after(59)));
    assert!(!silences.left_alone(laptop, after(61)), "never asked again");
    silences.note(laptop, after(61));
    assert!(silences.left_alone(laptop, after(100)), "asked every time");
    silences.answered(laptop);
    assert!(!silences.left_alone(laptop, after(100)));
}
