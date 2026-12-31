use super::*;
use std::time::SystemTime;

const S: Duration = Duration::from_secs(1);

impl Plan {
    fn is_due(&self, now: Instant) -> bool {
        self.due().is_some_and(|at| at <= now)
    }
}

fn plan() -> (Plan, Instant) {
    let now = Instant::now();
    (Plan::new(now, S), now)
}

#[test]
fn it_begins_with_a_pass_and_then_waits_for_a_change() {
    let (mut p, now) = plan();
    assert!(p.is_due(now));
    p.begins();
    p.went(now + S, S / 10, false);
    assert_eq!(p.due(), None);
    p.changed();
    assert!(p.is_due(now + 2 * S));
}

#[test]
fn after_a_long_pass_the_next_is_as_long_away_and_no_longer_than_half_a_minute() {
    let (mut p, now) = plan();
    p.begins();
    p.changed();
    p.went(now, 5 * S, false);
    assert_eq!(p.due(), Some(now + 5 * S));
    assert!(!p.is_due(now + 4 * S));
    p.went(now, 600 * S, false);
    assert_eq!(p.due(), Some(now + 30 * S));
}

#[test]
fn a_change_while_a_pass_goes_on_is_for_the_next_one() {
    let (mut p, now) = plan();
    p.begins();
    p.changed();
    p.went(now, Duration::ZERO, false);
    assert!(p.is_due(now));
}

#[test]
fn files_that_could_not_go_are_tried_again_ever_later_also_without_a_change() {
    let (mut p, now) = plan();
    for wait in [1, 2, 5, 10, 30, 60, 60] {
        p.begins();
        p.went(now, Duration::ZERO, true);
        assert_eq!(p.due(), Some(now + wait * S), "{wait}");
    }
    // A change doesn't wait for that.
    p.changed();
    assert!(p.is_due(now));
    p.begins();
    p.went(now, Duration::ZERO, false);
    assert_eq!(p.due(), None);
}

#[test]
fn a_pass_that_broke_off_is_made_again_and_at_once_when_the_computer_is_back() {
    let (mut p, now) = plan();
    for (n, wait) in [1, 2, 4, 8, 15, 15].into_iter().enumerate() {
        p.begins();
        assert_eq!(p.broke(now), n + 1);
        assert_eq!(p.due(), Some(now + wait * S), "{wait}");
    }
    p.at_once(now);
    assert!(p.is_due(now));
    assert_eq!(p.broke(now), 1);
}

#[test]
fn a_pass_that_gave_way_waits_for_nothing_but_room() {
    let (mut p, now) = plan();
    p.begins();
    p.gave_way();
    assert!(p.is_due(now));
}

/// As it begins to watch, or after the other computer was away: a pass has to
/// look, but nobody is told that a change never went.
#[test]
fn what_may_have_changed_is_looked_at_and_not_told_as_a_change() {
    let (mut p, now) = plan();
    assert!(p.waits(), "the two copies can differ from the start");
    p.begins();
    p.went(now, Duration::ZERO, false);
    p.may_have_changed();
    assert!(p.is_due(now) && !p.waits());
    p.begins();
    p.broke(now);
    assert!(p.due().is_some() && !p.waits());
    p.at_once(now);
    assert!(p.is_due(now) && !p.waits());
    // What did change stays so until a pass comes to its end.
    p.changed();
    p.at_once(now);
    p.begins();
    assert!(!p.waits());
    p.broke(now);
    assert!(p.waits());
    p.begins();
    p.gave_way();
    p.may_have_changed();
    assert!(p.waits());
    p.begins();
    p.went(now, Duration::ZERO, false);
    p.gave_way();
    assert!(!p.waits());
}

fn at(start: Moment, awake: u64, by_day: u64) -> Moment {
    Moment {
        at: start.at + Duration::from_secs(awake),
        day: start.day + Duration::from_secs(by_day),
    }
}

#[test]
fn it_ends_once_nothing_has_changed_for_long_enough() {
    let start = Moment {
        at: Instant::now(),
        day: SystemTime::now(),
    };
    let mut idle = Idle::new(start, Some(60 * S));
    assert_eq!(idle.left(at(start, 20, 20)), Some(40 * S));
    // Files changed, and a pass found that they are as they were.
    idle.noticed(at(start, 50, 50));
    assert_eq!(idle.left(at(start, 60, 60)), Some(50 * S));
    idle.looked(at(start, 60, 60), false, false);
    assert_eq!(idle.left(at(start, 60, 60)), Some(Duration::ZERO));
    // A file that a program keeps open all day is no change.
    idle.looked(at(start, 60, 60), false, true);
    assert_eq!(idle.left(at(start, 60, 60)), Some(Duration::ZERO));
    // One that its user goes on writing to is.
    idle.noticed(at(start, 58, 58));
    idle.looked(at(start, 60, 60), false, true);
    assert_eq!(idle.left(at(start, 90, 90)), Some(30 * S));
    idle.looked(at(start, 80, 80), true, false);
    assert_eq!(idle.left(at(start, 90, 90)), Some(50 * S));
    // So is one that was on its way as its pass broke off.
    idle.tried(at(start, 85, 85));
    assert_eq!(idle.left(at(start, 90, 90)), Some(55 * S));
    // Whatever the system said before that.
    idle.noticed(at(start, 83, 83));
    assert_eq!(idle.left(at(start, 90, 90)), Some(55 * S));
    assert!(idle.unsure());
    idle.looked(at(start, 86, 86), false, false);
    assert!(!idle.unsure());
    // A night asleep counts, whose hours one of the clocks doesn't have.
    assert_eq!(idle.left(at(start, 91, 30_000)), Some(Duration::ZERO));
    idle.set(None);
    assert_eq!(idle.left(at(start, 91, 30_000)), None);
}
