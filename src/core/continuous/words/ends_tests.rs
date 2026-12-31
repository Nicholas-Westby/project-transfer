//! What is said once one is over.

use super::super::began;
use super::super::tests::{facts, ongoing, what};
use super::*;

#[test]
fn its_end_says_why_unless_its_user_stopped_it() {
    let (push, pull) = (what(Direction::Push), what(Direction::Pull));
    let hour = End::Idle(Duration::from_secs(3600));
    let there = End::There(OverThere::Stopped);
    let cannot = End::Cannot("Laptop doesn't let this computer push to it.".into());
    let f = facts();
    assert_eq!(End::Stopped.line(&f), "Stopped.");
    assert_eq!(
        hour.line(&f),
        "Stopped by itself: nothing changed for 1 hour."
    );
    assert_eq!(there.line(&f), "Stopped: it was stopped on Laptop.");
    // It can't know what changed on a computer that it couldn't look at.
    let unheard = End::NoNews(Duration::from_secs(900));
    assert_eq!(
        unheard.line(&f),
        "Stopped by itself: no change came from Laptop for 15 minutes."
    );
    // A name keeps its capital.
    assert_eq!(
        cannot.line(&f),
        "Stopped: Laptop doesn't let this computer push to it."
    );
    assert_eq!(
        ended(&push, &f, &hour, came(14, 6)),
        "Stopped pushing `garden-planner` to Laptop as it changes: nothing changed for 1 hour. \
         It sent 14 files in 6 pushes."
    );
    assert_eq!(
        ended(&pull, &f, &End::Stopped, came(1, 1)),
        "Stopped pulling `garden-planner` from Laptop as it changes. It brought 1 file in 1 \
         pull."
    );
    assert_eq!(
        began(&push, &f),
        "Pushing `garden-planner` to Laptop as it changes."
    );
    let state = hour.state(&f, 0);
    assert!(state.starts_with("Stopped at "), "{state}");
    assert!(
        state.ends_with(": nothing changed for 1 hour"),
        "no full stop in a row: {state}"
    );
    assert_eq!(state.matches(':').count(), 2, "no seconds: {state}");
}

fn came(files: u64, passes: u64) -> Came {
    Came {
        files,
        passes,
        ..Came::default()
    }
}

/// What didn't go is said as it ends, whether or not it was before.
#[test]
fn files_that_never_went_are_told_of_at_the_end() {
    let (push, pull) = (what(Direction::Push), what(Direction::Pull));
    assert_eq!(
        never_went(&push, &["plan.md"]),
        "plan.md couldn't be pushed. It goes the next time this runs."
    );
    assert_eq!(
        never_went(&pull, &["plan.md"]),
        "plan.md couldn't be pulled. It comes the next time this runs."
    );
    assert_eq!(
        never_went(&pull, &["a.md", "b.md"]),
        "a.md and b.md couldn't be pulled. They come the next time this runs."
    );
    let last = |w, came, stuck| {
        let said = ended(w, &facts(), &End::Stopped, Came { stuck, ..came });
        said.split_once("changes. ").unwrap().1.to_owned()
    };
    assert_eq!(last(&push, came(0, 0), 1), "1 file couldn't be pushed.");
    assert_eq!(
        last(&pull, came(3, 2), 2),
        "It brought 3 files in 2 pulls. 2 files couldn't be pulled."
    );
}

/// "Nothing went" would be wrong where a pass broke off.
#[test]
fn a_pass_that_was_cut_short_is_told_of() {
    let (push, pull) = (what(Direction::Push), what(Direction::Pull));
    let last = |w, came, cut| {
        let said = ended(w, &facts(), &End::Stopped, Came { cut, ..came });
        said.split_once("changes. ").unwrap().1.to_owned()
    };
    assert_eq!(last(&push, came(0, 0), None), "Nothing went.");
    assert_eq!(
        last(&push, came(0, 0), Some(0)),
        "Its first push was cut short."
    );
    assert_eq!(
        last(&push, came(0, 0), Some(1)),
        "Its first push was cut short after 1 file."
    );
    assert_eq!(
        last(&pull, came(3, 2), Some(15)),
        "It brought 3 files in 2 pulls, and one more was cut short after 15 files."
    );
    assert_eq!(
        cut_short(&pull, 1_200),
        "The last pull was cut short after 1,200 files. The rest of it comes the next time this \
         runs."
    );
    let nothing = |direction| Ongoing {
        passes: 0,
        files: 0,
        ..ongoing(direction)
    };
    let theirs = |on| theirs_ended("Laptop", "web", &on, Over::There);
    assert_eq!(
        theirs(nothing(Direction::Push)),
        "Laptop ended its continuous push of `web`. Nothing came."
    );
    // This computer can't tell what a pull took that never came to its end.
    assert_eq!(
        theirs(nothing(Direction::Pull)),
        "Laptop ended its continuous pull of `web`."
    );
}

#[test]
fn another_computers_says_who_ended_it() {
    let theirs = ongoing(Direction::Push);
    let said = |how| theirs_ended("Laptop", "garden-planner", &theirs, how);
    assert_eq!(
        said(Over::There),
        "Laptop ended its continuous push of `garden-planner`. It brought 14 files in 6 pushes."
    );
    assert_eq!(
        said(Over::Here),
        "Stopped the continuous push of `garden-planner` that Laptop had on. It brought 14 files \
         in 6 pushes."
    );
    assert!(said(Over::Lost).starts_with("Nothing was heard of Laptop for a while"));
    assert!(said(Over::Refused).contains("this computer doesn't let it any more"));
}
