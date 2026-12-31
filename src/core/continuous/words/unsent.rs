//! What is said of changes that a continuous push or pull never brought over
//! before it ended.

use crate::core::continuous::facts::{Facts, What};
use crate::model::Direction;
use crate::units::clock;
use std::time::Duration;

/// What keeps passes from their end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::core::continuous) enum Bar {
    /// The other computer can't be reached.
    Offline,
    /// They fail.
    Failing,
    /// Another transfer has the turn, or is open in the window.
    Turn,
    /// All of it is over before one could look.
    Stopped,
}

/// What changed since the last pass that came to its end, and never went.
#[derive(Clone, Copy, Debug)]
pub(in crate::core::continuous) struct Never {
    /// How long ago that pass was, if there was one.
    pub(in crate::core::continuous) whole: Option<Duration>,
    /// Another one took a part of it before it was cut short.
    pub(in crate::core::continuous) but_some: bool,
    pub(in crate::core::continuous) why: Bar,
}

/// What of the changes never went, in a sentence.
pub(super) fn never(w: &What, f: &Facts, n: Never) -> String {
    let (peer, push) = (&f.peer, w.direction == Direction::Push);
    let nothing = if n.but_some {
        "Nothing else"
    } else {
        "Nothing"
    };
    let why = match n.why {
        Bar::Offline => "it couldn't be reached",
        Bar::Failing if push => "the last pushes failed",
        Bar::Failing => "the last pulls failed",
        Bar::Turn => "it was still waiting for its turn",
        Bar::Stopped => "it was stopped before that",
    };
    // The system tells of some changes twice, and then they went.
    let maybe = n.why == Bar::Stopped && !n.but_some;
    match (n.whole.map(the_last), push) {
        (Some(time), true) if maybe => {
            format!("What changed here in {time} may not have gone to {peer}, as {why}.")
        }
        (Some(time), false) if maybe => {
            format!("What changed on {peer} in {time} may not have come here, as {why}.")
        }
        (Some(time), true) => {
            format!("{nothing} that changed here in {time} went to {peer}, as {why}.")
        }
        (Some(time), false) => {
            format!("{nothing} that changed on {peer} in {time} came here, as {why}.")
        }
        (None, true) => format!("{nothing} went to {peer}, as {why}."),
        (None, false) => format!("{nothing} came from {peer}, as {why}."),
    }
}

/// "the last 16 minutes": never less than it is, and as close to it as reads
/// well, since what changed before that went.
fn the_last(time: Duration) -> String {
    let secs = time.as_secs();
    match (secs + 1, secs / 60 + 1) {
        (1, _) => "the last second".into(),
        (n, _) if n < 60 => format!("the last {n} seconds"),
        (_, 1) => "the last minute".into(),
        (_, n) if n < 60 => format!("the last {n} minutes"),
        (_, n) => format!("the last {}", clock(Duration::from_secs(n * 60))),
    }
}

/// The same for its output.
pub(in crate::core::continuous) fn waited(w: &What, f: &Facts, n: Never) -> String {
    let goes = match w.direction {
        Direction::Push => "goes",
        Direction::Pull => "comes",
    };
    let never = never(w, f, n);
    format!("{never} It {goes} the next time this runs.")
}

#[cfg(test)]
#[path = "unsent_tests.rs"]
mod tests;
