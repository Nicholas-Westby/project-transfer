use super::*;
use crate::file_watch::{self, Place};
use crate::ignore_rules::Matcher;
use crate::model::ProjectId;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use tokio::sync::mpsc;

const PULL: OnHere = OnHere {
    id: Uuid::from_u128(1),
    peer: InstanceId::from_u128(2),
    project: ProjectId::from_u128(3),
    direction: Direction::Pull,
};

/// The app stays for them as it closes. A computer that was put to sleep
/// hangs up on nobody, and would keep it for as long as it may stay.
#[tokio::test]
async fn an_app_that_closes_waits_for_none_that_is_over() {
    let (events, _heard) = mpsc::unbounded_channel();
    let on = FromOthers::default();
    let line = on.line();
    let holding = on.hold(PULL, &events).unwrap_or_else(|_| panic!());
    assert!(on.close(), "it has to hear of it");
    assert!(!on.quiet());
    on.end(&PULL, Over::Lost, &events);
    assert!(!on.close(), "nothing was heard of it for a while");
    assert!(!on.quiet(), "although its connection is open");
    drop((holding, line));
}

/// The other computer asks over two connections. What it sent over one can
/// come after it said over the other that all of it is over.
#[tokio::test]
async fn a_request_that_comes_after_the_end_brings_nothing_back() {
    let (events, _heard) = mpsc::unbounded_channel();
    let on = FromOthers::default();
    let numbered = |n| OnHere {
        id: Uuid::from_u128(n),
        ..PULL
    };
    let _held = on.hold(PULL, &events);
    // The end of the second one came before anything else of it.
    for what in [PULL, numbered(4)] {
        on.over(what.peer, what.id, &events);
        assert!(matches!(on.hold(what, &events), Err(Not::No(_))));
    }
    assert!(on.hold(numbered(5), &events).is_ok(), "another one");
}

/// The request is looked at again between two looks at what is on. Who is told
/// only that it is over takes that for a failure.
#[tokio::test]
async fn one_that_ends_while_it_is_looked_at_says_how() {
    let (events, _heard) = mpsc::unbounded_channel();
    let ends = |end: &dyn Fn(&FromOthers)| {
        let on = FromOthers::default();
        let holding = on.hold(PULL, &events).unwrap_or_else(|_| panic!());
        assert!(holding.still().is_ok());
        end(&on);
        let rules = IgnoreSpec::default();
        assert!(holding.watched(&[], &rules).is_err());
        let none = || -> FileWatch { panic!("nothing to watch for") };
        holding.watch(vec![], &rules, none).err()
    };
    let stopped = ends(&|on| on.stop(PULL.id, &events));
    assert!(matches!(stopped, Some(Not::Stopped)));
    let closing = ends(&|on| assert!(on.close()));
    assert!(matches!(closing, Some(Not::Closing)));
    let over = ends(&|on| on.over(PULL.peer, PULL.id, &events));
    assert!(matches!(over, Some(Not::No(_))));
}

/// The request is held in a loop that looks at the count first. One that
/// heard of the same change over and over kept a core busy all day.
#[tokio::test]
async fn a_wait_hears_only_of_what_is_not_in_the_count() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("plan.md"), "one").unwrap();
    let (events, _heard) = mpsc::unbounded_channel();
    let on = FromOthers::default();
    let holding = on.hold(PULL, &events).unwrap_or_else(|_| panic!());
    let rules = IgnoreSpec::default();
    let places = [dir.path().to_path_buf()];
    let watched = || {
        let watched = holding.watched(&places, &rules);
        watched.unwrap_or_else(|_| panic!("it is on"))
    };
    assert!(watched().is_none());
    let start = || watch(&places[0], &rules, holding.timing());
    let first = holding.watch(places.to_vec(), &rules, start);
    let mut first = first.unwrap_or_else(|_| panic!("it is on"));
    if first.count() == 0 {
        first.heard.changed().await.unwrap();
    }
    let mut now = watched().expect("the same files by the same rules");
    assert!(now.until.is_none(), "it can stay");
    let count = now.count();
    assert!(count > 0, "its first word is that it began");
    assert!(!now.heard.has_changed().unwrap(), "that is in the count");
    std::fs::write(dir.path().join("plan.md"), "two").unwrap();
    // First it hears that files begin to change, which is in no count.
    while now.count() == count {
        now.heard.changed().await.unwrap();
    }
    assert!(now.count() > count);
}

fn watch(root: &Path, rules: &IgnoreSpec, timing: file_watch::Timing) -> FileWatch {
    let place = Place {
        root: root.to_path_buf(),
        rules: Matcher::new(rules).unwrap(),
    };
    FileWatch::start(vec![place], timing)
}

/// Another list has all of the project read again. Until that may be, what
/// is heard goes by the one before.
#[tokio::test]
async fn requests_with_new_lists_start_one_watch_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    let (events, _heard) = mpsc::unbounded_channel();
    // It counts from before the first one begins, which a busy Mac takes a
    // while for.
    let files = file_watch::Timing {
        often: Duration::from_secs(5),
        ..Default::default()
    };
    let on = FromOthers::with(super::super::Timing {
        files,
        ..Default::default()
    });
    let places = vec![dir.path().to_path_buf()];
    let list = |n: usize| IgnoreSpec {
        patterns: vec![format!("{n}.txt")],
        ..Default::default()
    };
    let started = AtomicUsize::new(0);
    let all: Vec<_> = (0..20).map(|_| on.hold(PULL, &events)).collect();
    let all: Vec<_> = all.into_iter().flatten().collect();
    let asks = |n: usize| {
        let start = || {
            started.fetch_add(1, Relaxed);
            watch(&places[0], &list(n), files)
        };
        let seen = all[n].watch(places.clone(), &list(n), start);
        seen.unwrap_or_else(|_| panic!("it is on"))
    };
    let mut first = asks(0);
    assert!(first.until.is_none());
    if first.count() == 0 {
        first.heard.changed().await.unwrap();
    }
    let count = first.count();
    let second = asks(1);
    assert_eq!(second.count(), count, "it is told of the same files");
    // All of them wait for the same moment.
    tokio::time::sleep_until(second.until.unwrap().into()).await;
    for n in 1..20 {
        asks(n);
    }
    assert_eq!(started.load(Relaxed), 2);
    assert!(asks(1).count() > count, "and what came between is news");
}

/// Each that goes has something wait for the next one.
#[tokio::test]
async fn many_short_requests_leave_one_wait() {
    let (events, _heard) = mpsc::unbounded_channel();
    let on = FromOthers::default();
    for _ in 0..1_000 {
        drop(on.hold(PULL, &events));
    }
    let tasks = tokio::runtime::Handle::current().metrics();
    assert_eq!(tasks.num_alive_tasks(), 1);
}

#[tokio::test]
async fn one_that_nothing_is_heard_of_ends_after_the_last_word() {
    let (events, mut heard) = mpsc::unbounded_channel();
    let lost = Duration::from_millis(300);
    let on = FromOthers::with(super::super::Timing {
        lost,
        ..Default::default()
    });
    let mut last = Instant::now();
    for _ in 0..4 {
        drop(on.hold(PULL, &events));
        last = Instant::now();
        tokio::time::sleep(lost / 3).await;
    }
    assert!(matches!(
        heard.recv().await,
        Some(NetEvent::ContinuousBegan(PULL))
    ));
    let end = heard.recv().await;
    assert!(matches!(
        end,
        Some(NetEvent::ContinuousEnded(PULL, Over::Lost, _))
    ));
    assert!(last.elapsed() >= lost);
}
