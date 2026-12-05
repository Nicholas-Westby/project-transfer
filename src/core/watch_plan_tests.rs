use super::*;
use uuid::Uuid;

const MIN: Duration = Duration::from_secs(60);
const T0: i64 = 1_800_000_000_000;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn ms(d: Duration) -> i64 {
    i64::try_from(d.as_millis()).unwrap()
}

/// Checks on every 15 minutes, with the computer online and two starred
/// projects, at `at_ms`.
fn now(at_ms: i64) -> Now {
    Now {
        on: true,
        every: 15 * MIN,
        peer: Some(id(1)),
        online: true,
        busy: false,
        starred: vec![id(10), id(11)],
        at_ms,
    }
}

/// After two rounds of every starred project that took `took` each, the
/// last of them started at `at_ms`.
fn after(at_ms: i64, took: Duration) -> Round {
    let mut r = Round::default();
    decide(&now(at_ms), &mut Asks::default(), &mut r);
    r.started(at_ms);
    r.finished(took);
    r.finished(took);
    r
}

fn checks_all(plan: Plan) -> bool {
    matches!(plan, Plan::Check { all: true, .. })
}

#[test]
fn the_first_look_checks_every_starred_project() {
    let plan = decide(&now(T0), &mut Asks::default(), &mut Round::default());
    let both = vec![id(10), id(11)];
    assert_eq!(
        plan,
        Plan::Check {
            peer: id(1),
            list: both,
            all: true
        }
    );
}

#[test]
fn a_round_is_due_once_its_time_has_passed() {
    let mut r = after(T0, Duration::from_secs(2));
    let mut asks = Asks::default();
    let early = decide(&now(T0 + ms(14 * MIN)), &mut asks, &mut r);
    assert_eq!(early, Plan::Wait(Some(MIN)));
    assert!(checks_all(decide(
        &now(T0 + ms(15 * MIN)),
        &mut asks,
        &mut r
    )));
}

#[test]
fn a_night_asleep_counts_by_the_wall_clock() {
    // Timers stop while the computer sleeps; coming forward the morning
    // after must still check.
    let mut r = after(T0, Duration::from_secs(2));
    let mut asks = Asks {
        fresh: true,
        ..Asks::default()
    };
    assert!(checks_all(decide(
        &now(T0 + 8 * 3_600_000),
        &mut asks,
        &mut r
    )));
    // A clock set back past the last round can't tell its age, so checks.
    let mut r = after(T0, Duration::from_secs(2));
    let back = decide(&now(T0 - 60_000), &mut Asks::default(), &mut r);
    assert!(checks_all(back));
}

#[test]
fn coming_forward_checks_again_only_after_a_minute() {
    let mut r = after(T0, Duration::from_secs(2));
    let mut asks = Asks {
        fresh: true,
        ..Asks::default()
    };
    let soon = decide(&now(T0 + 30_000), &mut asks, &mut r);
    assert_eq!(soon, Plan::Wait(Some(15 * MIN - Duration::from_secs(30))));
    assert!(!asks.fresh, "a fresh round makes the ask lapse");
    asks.fresh = true;
    assert!(checks_all(decide(&now(T0 + 60_000), &mut asks, &mut r)));
}

#[test]
fn a_project_asked_for_goes_first_and_once() {
    let mut r = after(T0, Duration::from_secs(2));
    // 99 has no star.
    let mut asks = Asks {
        projects: vec![id(11), id(11), id(99)],
        ..Asks::default()
    };
    let one = decide(&now(T0 + 1_000), &mut asks, &mut r);
    let only = vec![id(11)];
    assert_eq!(
        one,
        Plan::Check {
            peer: id(1),
            list: only,
            all: false
        }
    );
    let mut asks = Asks {
        projects: vec![id(11)],
        all: true,
        ..Asks::default()
    };
    let every = decide(&now(T0 + 1_000), &mut asks, &mut r);
    let first = vec![id(11), id(10)];
    assert_eq!(
        every,
        Plan::Check {
            peer: id(1),
            list: first,
            all: true
        }
    );
}

#[test]
fn asks_wait_while_offline_or_busy_and_lapse_while_off() {
    let mut r = Round::default();
    let mut asks = Asks {
        projects: vec![id(10)],
        all: true,
        ..Asks::default()
    };
    let offline = Now {
        online: false,
        ..now(T0)
    };
    assert_eq!(decide(&offline, &mut asks, &mut r), Plan::Wait(Some(IDLE)));
    let busy = Now {
        busy: true,
        ..now(T0)
    };
    assert_eq!(decide(&busy, &mut asks, &mut r), Plan::Wait(Some(BUSY)));
    assert_eq!((asks.projects.clone(), asks.all), (vec![id(10)], true));
    let off = Now {
        on: false,
        ..now(T0)
    };
    assert_eq!(decide(&off, &mut asks, &mut r), Plan::Wait(None));
    assert!(asks.projects.is_empty() && !asks.all);
    // No star, or no computer: nothing to wait for but being asked.
    let none = Now {
        starred: vec![],
        ..now(T0)
    };
    assert_eq!(
        decide(&none, &mut Asks::default(), &mut r),
        Plan::Wait(None)
    );
    let alone = Now {
        peer: None,
        ..now(T0)
    };
    assert_eq!(
        decide(&alone, &mut Asks::default(), &mut r),
        Plan::Wait(None)
    );
}

#[test]
fn slow_rounds_space_out_the_next_unless_one_was_a_one_off() {
    // Two rounds of big projects, a minute and a half each, checked every
    // 5 minutes: the next waits 30.
    let mut r = after(T0, Duration::from_secs(90));
    let five = |at: i64| Now {
        every: 5 * MIN,
        ..now(at)
    };
    let mut asks = Asks::default();
    let plan = decide(&five(T0 + ms(29 * MIN)), &mut asks, &mut r);
    assert_eq!(plan, Plan::Wait(Some(MIN)));
    // A first round that hashed a lot, then a quick one: the quick one
    // counts.
    let mut r = after(T0, 10 * MIN);
    r.finished(Duration::from_secs(2));
    assert!(checks_all(decide(
        &five(T0 + ms(5 * MIN)),
        &mut asks,
        &mut r
    )));
}

#[test]
fn choosing_another_computer_starts_afresh() {
    let mut r = after(T0, Duration::from_secs(2));
    let other = Now {
        peer: Some(id(2)),
        ..now(T0 + 1_000)
    };
    assert!(checks_all(decide(&other, &mut Asks::default(), &mut r)));
}
