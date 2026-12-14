use super::super::testing::{group, step};
use super::*;

#[test]
fn a_condition_says_what_it_looks_at_and_no_more_than_it_does() {
    let steps = Before::of(&[step(1), step(2)]);
    let groups = Before::of(&[group("", [step(1)])]);
    let both = Before::of(&[group("", [step(1)]), step(2)]);
    let said = |w: When| [steps, groups, both].map(|b| w.said(b, false));
    assert_eq!(
        said(When::AllPassed),
        [
            "If all earlier steps passed",
            "If all earlier groups passed",
            "If all earlier steps and groups passed"
        ]
    );
    assert_eq!(
        said(When::Success),
        [
            "If the last step passed",
            "If the last group passed",
            "If the last step or group passed"
        ]
    );
    // One in a group says how far it looks.
    let within = When::ALL.map(|w| w.said(steps, true));
    assert_eq!(
        within,
        [
            "If all earlier steps in this group passed",
            "If the last step passed",
            "If the last step failed",
            "If any earlier step in this group failed",
            "Always"
        ]
    );
}

#[test]
fn a_repeat_says_what_ends_it_and_which_time_it_is() {
    let of = |until, times, wait_s| Repeat {
        until,
        times,
        wait_s,
    };
    let retry = of(Until::Passes, 5, 10);
    assert_eq!(
        retry.said(),
        "Until it passes, up to 5 times, 10 seconds apart"
    );
    assert_eq!(retry.pass(2), "try 2 of at most 5");
    assert_eq!(
        of(Until::Fails, 1_000, 1).said(),
        "Until it fails, up to 1,000 times, 1 second apart"
    );
    assert_eq!(of(Until::Count, 3, 0).said(), "3 times");
    assert_eq!(of(Until::Count, 3, 0).pass(3), "3 of 3");
}

#[test]
fn every_way_to_repeat_starts_within_the_limits() {
    for until in Until::ALL {
        let c = super::super::testing::chain([match step(1) {
            Item::Step(mut s) => {
                s.repeat = Some(Repeat::new(until));
                Item::Step(s)
            }
            group => group,
        }]);
        assert_eq!(c.check_shape(), Ok(()));
    }
}
