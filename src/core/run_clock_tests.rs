use super::*;
use crate::net::Printed;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// A clock whose run started `n` seconds ago.
fn started(n: u64) -> RunClock {
    let clock = RunClock::default();
    clock.start_at(Instant::now() - secs(n));
    clock
}

/// What a chain on another computer says at a step, `ran` seconds in.
fn at(ran: Option<u64>, still: bool) -> RunEvent {
    RunEvent::At {
        at: "Running 2 Deploy".into(),
        ran: ran.map(secs),
        still,
    }
}

/// Whether it stands at `n` seconds, or a little past it.
fn about(clock: &RunClock, n: u64) -> bool {
    clock
        .read()
        .is_some_and(|t| (secs(n)..secs(n + 60)).contains(&t))
}

#[test]
fn a_run_that_waits_has_no_time_yet_and_none_if_it_never_starts() {
    let clock = RunClock::default();
    assert_eq!((clock.read(), clock.next_second()), (None, None));
    clock.told(&RunEvent::Asked);
    clock.told(&RunEvent::Sending { done: 1, total: 2 });
    assert_eq!(clock.read(), None);
    assert_eq!(clock.end(None), None);
}

#[test]
fn everything_that_shows_a_run_reads_the_same_clock() {
    let clock = started(100);
    let shown = clock.clone();
    clock.start();
    assert!(about(&shown, 100), "starting twice starts nothing over");
    assert_eq!(clock.end(Some(secs(7))), Some(secs(7)));
    assert_eq!(shown.read(), Some(secs(7)));
    assert_eq!(shown, clock);
}

#[test]
fn a_time_stays_as_the_run_ended_with_it() {
    let clock = started(100);
    let took = clock.end(None);
    assert!(about(&clock, 100));
    let said = RunEvent::Printed(Printed {
        stderr: false,
        text: "late".into(),
        open: false,
    });
    clock.told(&said);
    clock.told(&at(Some(3), false));
    drop(clock.hold());
    assert_eq!((clock.read(), clock.next_second()), (took, None));
}

#[test]
fn it_stands_still_while_the_run_waits_and_goes_on_from_there() {
    let clock = started(100);
    let held = clock.hold();
    let at = clock.read();
    assert!(about(&clock, 100));
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!((clock.read(), clock.next_second()), (at, None));
    drop(held);
    assert!(clock.next_second().is_some());
    // The wait is left out for good.
    assert!(about(&clock, 100) && clock.read() >= at);
    // A run that ends while it waits took no longer for that.
    let held = clock.hold();
    let at = clock.read();
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(clock.end(None), at);
    drop(held);
    assert_eq!(clock.read(), at);
}

/// A chain takes no less time than the steps it ran.
#[test]
fn a_wait_ends_when_what_it_was_for_started() {
    let chain = started(100);
    let held = chain.hold();
    // Its process started a while before the chain hears of it.
    held.until(Instant::now() - secs(5));
    assert!(about(&chain, 105) && chain.next_second().is_some());
}

/// The other computer knows what its chain waited for.
#[test]
fn a_run_elsewhere_goes_by_what_that_computer_says() {
    let clock = RunClock::default();
    clock.told(&RunEvent::Started);
    assert!(about(&clock, 0));
    clock.told(&at(Some(200), false));
    assert!(about(&clock, 200) && !clock.still());
    // It waits for somebody there, and then it doesn't.
    clock.told(&at(Some(300), true));
    assert_eq!((clock.read(), clock.next_second()), (Some(secs(300)), None));
    clock.told(&at(Some(300), false));
    assert!(about(&clock, 300) && clock.next_second().is_some());
    // An older version says nothing of it.
    clock.told(&at(None, false));
    assert!(about(&clock, 300));
}

#[test]
fn a_run_elsewhere_whose_start_an_older_version_never_told_counts_from_its_first_step() {
    let clock = RunClock::default();
    clock.told(&at(None, false));
    assert!(about(&clock, 0));
}

#[test]
fn the_next_second_is_never_more_than_one_away() {
    let clock = RunClock::default();
    clock.start_at(Instant::now() - Duration::from_millis(12_300));
    let next = clock.next_second().unwrap();
    assert!(next <= secs(1) && !next.is_zero(), "{next:?}");
}

/// A transfer that someone on the other computer approves starts once they
/// have. Until then it is known what it waits for, also after it is over.
#[test]
fn a_transfer_takes_no_time_while_it_waits_for_approval() {
    let clock = RunClock::default();
    assert!(!clock.unapproved());
    clock.reached(Stage::Asked);
    assert!(clock.unapproved());
    assert_eq!((clock.read(), clock.end(None)), (None, None));
    assert!(clock.unapproved());
    clock.reached(Stage::Cleared);
    assert!(!clock.unapproved() && clock.read().is_some());
    // One that nobody has to approve starts at once.
    let free = RunClock::default();
    free.reached(Stage::Cleared);
    assert!(!free.unapproved() && free.read().is_some());
}
