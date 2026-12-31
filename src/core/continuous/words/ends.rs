//! What is said once a continuous push or pull is over: why, and what came
//! of it.

use super::unsent::{Never, never};
use super::{doing, files, names, tally};
use crate::core::Ongoing;
use crate::core::continuous::facts::{Facts, What};
use crate::model::Direction;
use crate::net::Over;
use crate::remote_commands::quiet_time;
use crate::transfer::continuous::OverThere;
use crate::units::time_of_day;
use std::time::Duration;

/// How one ended.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::core::continuous) enum End {
    /// By its user.
    Stopped,
    /// The app closes here.
    Quit,
    /// Nothing changed for this long.
    Idle(Duration),
    /// No change came for this long from a computer that it couldn't look at
    /// in the end.
    NoNews(Duration),
    There(OverThere),
    /// Its user changed what it goes by, such as the computer.
    Changed(String),
    /// It can't go on, for this reason.
    Cannot(String),
}

impl End {
    /// Whether the other computer has to be told. It knows what it said
    /// itself, and an app that closes doesn't stay for one that is `away`.
    pub(in crate::core::continuous) fn is_news(&self, away: bool) -> bool {
        match self {
            End::There(_) => false,
            End::Quit => !away,
            _ => true,
        }
    }
}

/// It is over in the middle of a pass, which moved so many files by then.
pub(in crate::core::continuous) fn cut_short(w: &What, after: u64) -> String {
    let (last, goes) = match w.direction {
        Direction::Push => ("push", "goes"),
        Direction::Pull => ("pull", "comes"),
    };
    format!(
        "The last {last} was cut short{}. The rest of it {goes} the next time this runs.",
        after_files(after)
    )
}

/// " after 15 files", if any went.
fn after_files(n: u64) -> String {
    match n {
        0 => String::new(),
        n => format!(" after {}", files(n)),
    }
}

/// It is over, and files that the last pass couldn't move are still where
/// they were.
pub(in crate::core::continuous) fn never_went(w: &What, all: &[&str]) -> String {
    let (it, s) = match all.len() {
        1 => ("It", "s"),
        _ => ("They", ""),
    };
    let (done, goes) = match w.direction {
        Direction::Push => ("pushed", "go"),
        Direction::Pull => ("pulled", "come"),
    };
    // "goes", but "comes".
    let s = if (goes, s) == ("go", "s") { "es" } else { s };
    let all = names(all.iter().copied());
    format!("{all} couldn't be {done}. {it} {goes}{s} the next time this runs.")
}

/// What one moved by the time it is over.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::core::continuous) struct Came {
    pub(in crate::core::continuous) files: u64,
    pub(in crate::core::continuous) passes: u64,
    /// Another pass was cut short, after this many files.
    pub(in crate::core::continuous) cut: Option<u64>,
    /// Files that couldn't go up to the end.
    pub(in crate::core::continuous) stuck: u64,
    pub(in crate::core::continuous) waits: Option<Never>,
    /// A folder was left out up to the end.
    pub(in crate::core::continuous) left_out: bool,
}

impl Came {
    /// Whether its user has to know more than that it is over.
    pub(in crate::core::continuous) fn needs_a_look(&self) -> bool {
        self.stuck > 0 || self.waits.is_some() || self.left_out
    }

    /// Whether not all of it went.
    pub(in crate::core::continuous) fn short(&self) -> bool {
        self.cut.is_some() || self.needs_a_look()
    }
}

/// How the row of one stands that ended before all of it went.
pub(in crate::core::continuous) fn short(w: &What, at_ms: i64) -> String {
    let went = match w.direction {
        Direction::Push => "went",
        Direction::Pull => "came",
    };
    format!("Stopped at {} before all of it {went}", minute(at_ms))
}

/// That it is over, with what came of it.
pub(in crate::core::continuous) fn ended(w: &What, f: &Facts, end: &End, came: Came) -> String {
    let why = match end.why(f) {
        Some(why) => format!(": {}", lowered(&why)),
        None => ".".into(),
    };
    let (verb, noun) = match w.direction {
        Direction::Push => ("sent", "push"),
        Direction::Pull => ("brought", "pull"),
    };
    let mut sent = match (came.passes, came.cut) {
        (0, None) if came.stuck > 0 || came.waits.is_some() => String::new(),
        (0, None) => " Nothing went.".into(),
        (0, Some(n)) => format!(" Its first {noun} was cut short{}.", after_files(n)),
        (passes, cut) => {
            let more = |n| format!(", and one more was cut short{}", after_files(n));
            let more = cut.map(more).unwrap_or_default();
            let tally = tally(w.direction, came.files, passes);
            format!(" It {verb} {tally}{more}.")
        }
    };
    if came.stuck > 0 {
        sent += &format!(" {} couldn't be {noun}ed.", files(came.stuck));
    }
    if let Some(n) = came.waits {
        sent += &format!(" {}", never(w, f, n));
    }
    if came.left_out {
        sent += " A folder was left out, for the reason in its output.";
    }
    format!("Stopped p{}{why}{sent}", doing(w, f))
}

/// One of another computer's, over for `how`. `on` says what came of it.
pub(in crate::core::continuous) fn theirs_ended(
    peer: &str,
    name: &str,
    on: &Ongoing,
    how: Over,
) -> String {
    let (kind, verb) = match on.direction {
        Direction::Push => ("push", "brought"),
        Direction::Pull => ("pull", "took"),
    };
    let came = match (on.passes, on.direction) {
        (0, Direction::Push) => " Nothing came.".into(),
        // One that was cut short may have taken some, which nothing tells.
        (0, Direction::Pull) => String::new(),
        (n, _) => format!(" It {verb} {}.", tally(on.direction, on.files, n)),
    };
    let what = format!("continuous {kind} of `{name}`");
    match how {
        Over::There => format!("{peer} ended its {what}.{came}"),
        Over::Here => format!("Stopped the {what} that {peer} had on.{came}"),
        Over::Lost => {
            format!("Nothing was heard of {peer} for a while, so its {what} is over here.{came}")
        }
        Over::Refused => format!(
            "The {what} that {peer} had on is over, as this computer doesn't let it any more.\
             {came}"
        ),
    }
}

/// The last line of the output of one that was never on.
pub(in crate::core::continuous) fn not_started(why: &str) -> String {
    format!("Didn't start. {why}")
}

/// One that ended before its first pass was through.
pub(in crate::core::continuous) fn never_began(w: &What, f: &Facts, why: &str) -> String {
    let (name, peer) = (&f.project, &f.peer);
    match w.direction {
        Direction::Push => format!("Could not keep pushing `{name}` to {peer}: {why}"),
        Direction::Pull => format!("Could not keep pulling `{name}` from {peer}: {why}"),
    }
}

impl End {
    /// Why, in a sentence, where it wasn't its user who stopped it here.
    pub(in crate::core::continuous) fn why(&self, f: &Facts) -> Option<String> {
        Some(match self {
            End::Stopped => return None,
            End::Quit => "Project Transfer closed.".into(),
            End::Idle(time) => format!("Nothing changed for {}.", quiet_time(*time)),
            End::NoNews(time) => {
                format!("No change came from {} for {}.", f.peer, quiet_time(*time))
            }
            End::There(OverThere::Stopped) => format!("It was stopped on {}.", f.peer),
            End::There(OverThere::Closed) => {
                format!("Project Transfer was closed on {}.", f.peer)
            }
            End::Changed(why) | End::Cannot(why) => why.clone(),
        })
    }

    /// The last line of its output.
    pub(in crate::core::continuous) fn line(&self, f: &Facts) -> String {
        match (self, self.why(f)) {
            (End::Idle(_) | End::NoNews(_), Some(why)) => {
                format!("Stopped by itself: {}", lowered(&why))
            }
            (_, Some(why)) => format!("Stopped: {}", lowered(&why)),
            (_, None) => "Stopped.".into(),
        }
    }

    /// How its row stands from then on.
    pub(in crate::core::continuous) fn state(&self, f: &Facts, at_ms: i64) -> String {
        let at = minute(at_ms);
        match self.why(f) {
            Some(why) => format!("Stopped at {at}: {}", lowered(why.trim_end_matches('.'))),
            None => format!("Stopped at {at}"),
        }
    }
}

/// The time of day without the seconds.
fn minute(at_ms: i64) -> String {
    let at = time_of_day(at_ms);
    at.rsplit_once(':').map_or(at.clone(), |(at, _)| at.into())
}

/// A sentence as it goes on after a colon. What starts with a name keeps its
/// capital: only the app's own first words are known not to be one.
fn lowered(text: &str) -> String {
    let own = ["Nothing ", "No ", "It ", "The ", "Someone "];
    match own.iter().any(|start| text.starts_with(start)) {
        true => text[..1].to_lowercase() + &text[1..],
        false => text.into(),
    }
}

#[cfg(test)]
#[path = "ends_tests.rs"]
mod tests;
