use super::*;
use crate::core::PeerView;
use crate::model::{Peer, Permissions};
use uuid::Uuid;

pub(in crate::ui) fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// Studio, with garden-planner (10) and Laptop (3) paired.
pub(in crate::ui) fn state() -> UiState {
    let me = r#"{"id":"00000000-0000-0000-0000-000000000001","name":"Studio",
        "projects_folder":"/Users/jdoe/Dev"}"#;
    let mut s = UiState::new(serde_json::from_str(me).unwrap(), 0);
    s.peers.push(PeerView {
        peer: Peer {
            id: id(3),
            name: "Laptop".into(),
            fingerprint: String::new(),
            allows: Permissions::default(),
            granted: Permissions::default(),
            last_address: None,
            via: None,
        },
        online: true,
        address: None,
        last_seen_ms: None,
    });
    let project = serde_json::json!({"id": id(10), "name": "garden-planner",
        "folders": [], "primary": id(20), "commands": [], "last_transfer": null});
    s.projects.push(serde_json::from_value(project).unwrap());
    s
}

/// One with Laptop that this computer started, with 3 files in 2 passes.
pub(in crate::ui) fn on(direction: Direction) -> Ongoing {
    Ongoing {
        id: id(9),
        command: Some(id(30)),
        project: id(10),
        peer: id(3),
        direction,
        files: 3,
        passes: 2,
        last: None,
        now: OnNow::Waiting,
        left: 0,
        stuck: 0,
        slow: false,
    }
}

fn theirs(direction: Direction) -> Ongoing {
    Ongoing {
        command: None,
        ..on(direction)
    }
}

/// `on` so many seconds after its last pass, as the bar tells it.
fn after(on: Ongoing, secs: u64) -> Said {
    let at = Instant::now();
    let on = Ongoing {
        last: Some(at),
        ..on
    };
    said(&state(), &on, at + Duration::from_secs(secs))
}

#[test]
fn the_bar_says_what_goes_where_and_how_it_went_so_far() {
    let said = after(on(Direction::Push), 12);
    assert_eq!(said.what, "Pushing garden-planner to Laptop as it changes");
    assert_eq!(said.trouble, None);
    assert_eq!(
        said.goes.as_deref(),
        Some("3 files in 2 pushes, last one 12 s ago")
    );
    let what = |on| after(on, 0).what;
    assert_eq!(
        what(on(Direction::Pull)),
        "Pulling garden-planner from Laptop as it changes"
    );
    assert_eq!(
        what(theirs(Direction::Push)),
        "Laptop is pushing garden-planner here as it changes"
    );
    assert_eq!(
        what(theirs(Direction::Pull)),
        "Laptop is pulling garden-planner from here as it changes"
    );
}

#[test]
fn what_is_in_its_way_is_said_apart_from_how_it_goes() {
    let push = || on(Direction::Push);
    let at = |on: Ongoing| {
        let said = after(on, 0);
        (said.trouble.unwrap_or_default(), said.goes.unwrap())
    };
    let went = "3 files in 2 pushes, last one just now";
    let (trouble, goes) = at(Ongoing {
        now: OnNow::Offline,
        ..push()
    });
    assert_eq!(trouble, "Laptop can't be reached, trying again");
    assert_eq!(goes, went);
    let (trouble, _) = at(Ongoing {
        now: OnNow::Trouble,
        ..push()
    });
    assert_eq!(trouble, "the last push failed, trying again");
    let (trouble, _) = at(Ongoing {
        now: OnNow::Away,
        left: 2,
        ..push()
    });
    assert_eq!(trouble, "a folder is left out for now");
    let (trouble, _) = at(Ongoing {
        left: 2,
        stuck: 1,
        ..push()
    });
    assert_eq!(
        trouble,
        "1 file couldn't be pushed, trying again · 2 files changed on Laptop, left alone"
    );
    let (trouble, _) = at(Ongoing {
        left: 1,
        ..on(Direction::Pull)
    });
    assert_eq!(trouble, "1 file changed here, left alone");
    let moving = |percent| OnNow::Moving { files: 3, percent };
    let ways = [
        (moving(None), "pushing 3 files…"),
        (moving(Some(61)), "pushing 3 files… 61%"),
        (
            OnNow::GivesWay,
            "waiting for the transfer that is open here",
        ),
        (
            OnNow::Queues,
            "waiting for another transfer in the background",
        ),
    ];
    for (now, says) in ways {
        let (trouble, goes) = at(Ongoing { now, ..push() });
        assert_eq!((trouble.as_str(), goes.as_str()), ("", says));
    }
}

#[test]
fn before_anything_went_the_bar_says_so() {
    let s = state();
    let at = |now| {
        said(
            &s,
            &Ongoing {
                now,
                ..on(Direction::Push)
            },
            Instant::now(),
        )
        .goes
    };
    assert_eq!(at(OnNow::Starting).as_deref(), Some("starting…"));
    assert_eq!(at(OnNow::Waiting).as_deref(), Some("nothing pushed yet"));
    assert_eq!(at(OnNow::Offline), None);
    // A computer that a pull reads never hears what it removed elsewhere.
    let first = |on: Ongoing| said(&s, &on, Instant::now()).goes.unwrap();
    assert_eq!(first(on(Direction::Pull)), "nothing pulled yet");
    assert_eq!(first(theirs(Direction::Push)), "nothing pushed yet");
    assert_eq!(first(theirs(Direction::Pull)), "no file pulled yet");
}

#[test]
fn a_time_counts_seconds_for_a_minute_and_then_minutes() {
    let secs = |n| ago(Duration::from_secs(n));
    assert_eq!(secs(0), "just now");
    assert_eq!(secs(4), "just now");
    assert_eq!(secs(5), "5 s ago");
    assert_eq!(secs(59), "59 s ago");
    assert_eq!(secs(60), "1 min ago");
    assert_eq!(secs(3599), "59 min ago");
    assert_eq!(secs(3600), "1 hour ago");
    assert_eq!(secs(7200), "2 hours ago");
}

/// The window is drawn again when the words change and no sooner: once a
/// second for a minute, then once a minute.
#[test]
fn the_words_say_when_they_read_otherwise() {
    for millis in [
        0, 4_900, 5_000, 12_300, 59_900, 61_000, 3_599_000, 9_000_000,
    ] {
        let age = Duration::from_millis(millis);
        let next = age + reads_so_for(age);
        assert_ne!(ago(next), ago(age), "{millis}");
        assert_eq!(ago(next - Duration::from_millis(1)), ago(age), "{millis}");
    }
    let wait = |secs| reads_so_for(Duration::from_secs(secs)).as_secs();
    assert_eq!(wait(12), 1);
    assert_eq!(wait(65), 55);
}

/// Its room is the same whatever it says, so that a line never goes from
/// one row to two and back.
#[test]
fn room_is_kept_for_all_it_may_say() {
    let s = state();
    let new = Ongoing {
        files: 0,
        passes: 0,
        now: OnNow::Starting,
        ..on(Direction::Push)
    };
    let stuck = Ongoing {
        last: Some(Instant::now()),
        now: OnNow::Offline,
        stuck: 2,
        ..on(Direction::Push)
    };
    let long = longest(&s, &new);
    assert_eq!(long, longest(&s, &stuck));
    assert_eq!(long.what, said(&s, &new, Instant::now()).what);
    assert_eq!(long.trouble, None);
    assert_eq!(
        long.goes.as_deref(),
        Some("9,999 files in 9,999 pushes, last one 59 min ago")
    );
}

#[test]
fn the_taskbar_names_the_one_that_is_on_and_counts_more() {
    let mut s = state();
    assert_eq!(title(&s), "Project Transfer");
    s.continuous.push(on(Direction::Push));
    assert_eq!(
        title(&s),
        "Pushing garden-planner to Laptop · Project Transfer"
    );
    s.continuous.push(theirs(Direction::Pull));
    assert_eq!(title(&s), "2 continuous transfers on · Project Transfer");
}

#[test]
fn a_projects_mark_starts_with_the_one_that_is_on() {
    let mut s = state();
    let pal = *Palette::look(crate::ui::theme::Look::Dark);
    let checked = || Some(Mark::plain("→2", pal.here, "2 files changed here."));
    let of = |s: &UiState, checked| mark(s, id(10), &pal, checked);
    assert_eq!(of(&s, checked()).unwrap().text, "→2");
    assert!(of(&s, None).is_none());
    s.continuous.push(on(Direction::Push));
    let m = of(&s, checked()).unwrap();
    assert_eq!(m.text, "↻ →2");
    assert_eq!(m.parts[0], (LOOP.to_string(), pal.route));
    assert_eq!(
        m.said,
        "Pushing to Laptop as it changes. 2 files changed here."
    );
    // What is in its way shows without its colour too.
    s.continuous[0].left = 1;
    let m = of(&s, None).unwrap();
    assert_eq!(m.parts, [("↻!".to_string(), pal.changed)]);
    assert_eq!(
        m.said,
        "Pushing to Laptop as it changes: 1 file changed on Laptop, left alone."
    );
    assert!(mark(&s, id(11), &pal, None).is_none(), "another project");
}

#[test]
fn home_says_who_does_what_with_a_project_and_what_is_in_the_way() {
    let mut s = state();
    assert_eq!(at_home(&s, id(10)), None);
    s.continuous.push(on(Direction::Push));
    let said = |s: &UiState| at_home(s, id(10)).unwrap();
    assert_eq!(said(&s), ("Pushing to Laptop as it changes".into(), None));
    s.continuous.push(Ongoing {
        now: OnNow::Offline,
        ..theirs(Direction::Pull)
    });
    let (words, trouble) = said(&s);
    assert_eq!(
        words,
        "Pushing to Laptop · Laptop is pulling from here as it changes"
    );
    assert_eq!(
        trouble.as_deref(),
        Some("Laptop can't be reached, trying again")
    );
}

#[test]
fn those_without_a_line_of_their_own_are_counted() {
    let mut s = state();
    s.continuous = vec![on(Direction::Push); 5];
    assert_eq!(rest(&s, 3), ("and 2 more".into(), None));
    assert_eq!(rest(&s, 0).0, "5 continuous transfers are on");
    // The first one has its own line, which says what is wrong with it.
    s.continuous[0].left = 1;
    assert_eq!(rest(&s, 3).1, None);
    s.continuous[4].left = 1;
    assert_eq!(rest(&s, 3).1.as_deref(), Some("1 needs a look"));
    s.continuous[3].stuck = 1;
    assert_eq!(rest(&s, 3).1.as_deref(), Some("2 need a look"));
}
