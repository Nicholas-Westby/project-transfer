use super::super::tests::{facts, what};
use super::*;

/// Also where nothing kept them but the end.
#[test]
fn what_never_went_is_told_with_the_reason() {
    let (push, pull) = (what(Direction::Push), what(Direction::Pull));
    let never = |secs: Option<u64>, but_some, why| Never {
        whole: secs.map(Duration::from_secs),
        but_some,
        why,
    };
    let said = |w, n| waited(w, &facts(), n);
    assert_eq!(
        said(&push, never(Some(130), false, Bar::Turn)),
        "Nothing that changed here in the last 3 minutes went to Laptop, as it was still waiting \
         for its turn. It goes the next time this runs."
    );
    assert_eq!(
        said(&pull, never(Some(5), false, Bar::Stopped)),
        "What changed on Laptop in the last 6 seconds may not have come here, as it was stopped \
         before that. It comes the next time this runs."
    );
    assert_eq!(
        said(&push, never(Some(0), false, Bar::Stopped)),
        "What changed here in the last second may not have gone to Laptop, as it was stopped \
         before that. It goes the next time this runs."
    );
    assert_eq!(
        said(&push, never(Some(70), true, Bar::Stopped)),
        "Nothing else that changed here in the last 2 minutes went to Laptop, as it was stopped \
         before that. It goes the next time this runs."
    );
    assert_eq!(
        said(&push, never(None, false, Bar::Turn)),
        "Nothing went to Laptop, as it was still waiting for its turn. It goes the next time \
         this runs."
    );
    // A push that was cut short by then took some of it.
    assert_eq!(
        said(&push, never(Some(3_600), true, Bar::Offline)),
        "Nothing else that changed here in the last 1 h 1 min went to Laptop, as it couldn't be \
         reached. It goes the next time this runs."
    );
    let spans = [0, 1, 58, 59, 60, 120].map(|s| the_last(Duration::from_secs(s)));
    let read = [
        "second",
        "2 seconds",
        "59 seconds",
        "minute",
        "2 minutes",
        "3 minutes",
    ];
    assert_eq!(spans, read.map(|t| format!("the last {t}")));
}
