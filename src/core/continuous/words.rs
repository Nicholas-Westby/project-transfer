//! What is said of a continuous push or pull: in its output, in its row and
//! in Activity. What the bar over the window says is the window's.

use super::facts::{Facts, What};
use super::state::{OnNow, Ongoing};
use crate::core::{HowOn, name_list, placed};
use crate::model::Direction;
use crate::plain;
use crate::transfer::changed::Edit;
use crate::transfer::continuous::{Unheld, Went};
use crate::transfer::{Failure, LeftOut};
use crate::units::time_of_day;

mod ends;
mod stays;
mod unsent;
pub(super) use ends::{
    Came, End, cut_short, ended, never_began, never_went, not_started, short, theirs_ended,
};
pub(super) use stays::{clash, left, removed};
pub(super) use unsent::{Bar, Never, waited};

/// How many files a line names, before it says how many more there are.
const NAMED: usize = 3;

/// "plan.md, notes/todo.md, a.txt and 12 more".
pub(super) fn names<'a>(all: impl IntoIterator<Item = &'a str>) -> String {
    let mut all: Vec<String> = all.into_iter().map(plain::line).collect();
    // "and 1 more" would take the room of the name.
    if all.len() > NAMED + 1 {
        let more = all.split_off(NAMED).len();
        all.push(format!("{} more", crate::units::count(more)));
    }
    name_list(&all)
}

pub(super) fn files(n: u64) -> String {
    match n {
        1 => "1 file".into(),
        n => format!("{} files", crate::units::count(n as usize)),
    }
}

/// "14 pushes".
fn times(direction: Direction, passes: u64) -> String {
    let noun = match (direction, passes) {
        (Direction::Push, 1) => "push",
        (Direction::Push, _) => "pushes",
        (Direction::Pull, 1) => "pull",
        (Direction::Pull, _) => "pulls",
    };
    format!("{} {noun}", crate::units::count(passes as usize))
}

impl Ongoing {
    /// "14 files in 6 pushes".
    pub fn tally(&self) -> String {
        tally(self.direction, self.files, self.passes)
    }

    /// How its row stands while it is on: "On", "On · 14 pushes" or what is
    /// in its way, which the row has room for only in few words.
    pub fn how(&self) -> HowOn {
        let push = self.direction == Direction::Push;
        let (words, look) = match self.now {
            OnNow::Starting => ("Starting…".into(), false),
            OnNow::Moving { files: n, .. } => {
                let does = if push { "pushing" } else { "pulling" };
                (format!("On · {does} {}…", files(n)), false)
            }
            OnNow::Offline => ("On · computer can't be reached".into(), true),
            OnNow::GivesWay => ("On · waits for a transfer".into(), false),
            OnNow::Queues => ("On · waits for its turn".into(), false),
            OnNow::Away => ("On · a folder is left out".into(), true),
            OnNow::Trouble if push => ("On · last push failed".into(), true),
            OnNow::Trouble => ("On · last pull failed".into(), true),
            OnNow::Waiting if self.stuck > 0 => {
                (format!("On · {} to try again", files(self.stuck)), true)
            }
            OnNow::Waiting if self.left > 0 => {
                (format!("On · {} left alone", files(self.left)), true)
            }
            OnNow::Waiting if self.passes == 0 => ("On".into(), false),
            OnNow::Waiting => (
                format!("On · {}", times(self.direction, self.passes)),
                false,
            ),
        };
        HowOn { words, look }
    }
}

fn tally(direction: Direction, moved: u64, passes: u64) -> String {
    format!("{} in {}", files(moved), times(direction, passes))
}

/// What a pass moved: "Pushed plan.md and a.txt. Removed old.md on Laptop."
pub(super) fn moved(w: &What, f: &Facts, went: &[Went]) -> String {
    let path = |gone: bool| {
        let of = went
            .iter()
            .filter(move |w| (w.edit == Edit::Removed) == gone);
        let of = of.map(|w| match gone && w.rel.ends_with('/') {
            true => format!("{} ({})", w.path(), files(w.files)),
            false => w.path(),
        });
        of.collect::<Vec<_>>()
    };
    let (came, gone) = (path(false), path(true));
    let mut said = Vec::new();
    if !came.is_empty() {
        let did = match w.direction {
            Direction::Push => "Pushed",
            Direction::Pull => "Pulled",
        };
        said.push(format!("{did} {}.", names(came.iter().map(|s| &**s))));
    }
    if !gone.is_empty() {
        let at = match w.direction {
            Direction::Push => format!("on {}", f.peer),
            Direction::Pull => "here".into(),
        };
        said.push(format!(
            "Removed {} {at}.",
            names(gone.iter().map(|s| &**s))
        ));
    }
    said.join(" ")
}

/// Why the file `name` couldn't go.
pub(super) fn stuck(w: &What, f: &Facts, name: &str, failure: &Failure) -> String {
    let why = placed(&failure.why, failure.place, &f.peer);
    let name = plain::line(name);
    format!(
        "Couldn't {} {name}: {} It is tried again.",
        does(w),
        unmarked(&plain::line(&why))
    )
}

/// Why nothing goes of a folder.
pub(super) fn left_out(o: &LeftOut) -> String {
    let name = plain::line(&o.name);
    format!("Left out {name}: {}", unmarked(&o.reason))
}

pub(super) fn goes_again(folder: &str) -> String {
    format!("{} is no longer left out.", plain::line(folder))
}

/// The other computer doesn't know that anything of the kind is on, and
/// looks at no file once more before it writes over it.
pub(super) fn older(f: &Facts) -> String {
    format!(
        "{} has an older version of Project Transfer: it doesn't show there that this is on, \
         nobody can stop it there, and what someone saves there in the middle of a push can be \
         replaced or removed. Update it to change that.",
        f.peer
    )
}

/// The first line, where nothing went by the first pass.
pub(super) fn nothing_yet(w: &What, f: &Facts) -> String {
    match w.direction {
        Direction::Push => format!(
            "Nothing to push yet. What changes here goes to {} from now on.",
            f.peer
        ),
        Direction::Pull => format!(
            "Nothing to pull yet. What changes on {} comes here from now on.",
            f.peer
        ),
    }
}

/// `text` for an output, which sets nothing between backticks in mono as
/// Activity does.
pub(super) fn unmarked(text: &str) -> String {
    text.replace('`', "")
}

/// A name that one of the two disks can't hold, with a preview's reason.
pub(super) fn unheld(w: &What, f: &Facts, name: &Unheld) -> String {
    let path = plain::line(&name.path);
    let why = plain::line(&name.why).replace('`', "\"");
    match name.sent {
        true => format!("Couldn't {} {path}: {why}", does(w)),
        false => format!("{path} stays on {}: {why}", receives(w, f)),
    }
}

/// So many names besides are like that, never just one.
pub(super) fn more_unheld(w: &What, f: &Facts, n: usize, sent: bool) -> String {
    let others = format!("{} other names", crate::units::count(n));
    let what = match sent {
        true => "couldn't go either".to_owned(),
        false => format!("stay on {} too", receives(w, f)),
    };
    format!(
        "{others} {what}. A {}'s preview has them, with why.",
        does(w)
    )
}

fn does(w: &What) -> &'static str {
    match w.direction {
        Direction::Push => "push",
        Direction::Pull => "pull",
    }
}

/// The computer that the files come to.
fn receives<'a>(w: &What, f: &'a Facts) -> &'a str {
    match w.direction {
        Direction::Push => &f.peer,
        Direction::Pull => "this computer",
    }
}

/// Changes are looked for, as the system doesn't tell of them.
pub(super) fn slow(w: &What, f: &Facts, watches: bool) -> String {
    let every = "looks for changes every few seconds instead.";
    match (w.direction, watches) {
        (Direction::Pull, _) => format!(
            "The system of {} doesn't tell of all changes in these folders, so it {every}",
            f.peer
        ),
        (Direction::Push, true) => format!(
            "This project has more folders than this computer may watch at once, so it {every}"
        ),
        (Direction::Push, false) => {
            format!("The system doesn't tell of changes in these folders, so this computer {every}")
        }
    }
}

pub(super) fn offline(f: &Facts) -> String {
    format!("{} can't be reached. It goes on once it is back.", f.peer)
}

pub(super) fn back(f: &Facts) -> String {
    format!("{} is back.", f.peer)
}

/// A line of its output, with the time.
pub(super) fn timed(at_ms: i64, text: &str) -> String {
    format!("{}  {text}", time_of_day(at_ms))
}

/// "Pushing `web` to Laptop as it changes": what it is, in Activity.
pub(super) fn doing(w: &What, f: &Facts) -> String {
    let name = &f.project;
    match w.direction {
        Direction::Push => format!("ushing `{name}` to {} as it changes", f.peer),
        Direction::Pull => format!("ulling `{name}` from {} as it changes", f.peer),
    }
}

pub(super) fn began(w: &What, f: &Facts) -> String {
    format!("P{}.", doing(w, f))
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
