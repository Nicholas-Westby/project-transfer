//! What the window says of the continuous pushes and pulls that are on,
//! this computer's and those of others: in the bar over it, at their
//! project in the list and on Home, and in its title.

use super::changes_words::Mark;
use super::theme::Palette;
use crate::core::{OnNow, Ongoing, UiState};
use crate::model::{Direction, InstanceId, ProjectId};
use crate::units::count;
use std::time::{Duration, Instant};

const APP: &str = "Project Transfer";
/// The mark of one that is on, where there is no room for words.
pub(super) const LOOP: &str = "↻";

/// What the bar says of one, a part for each look.
#[derive(Debug, PartialEq)]
pub(super) struct Said {
    /// "Pushing garden-planner to Laptop as it changes".
    pub what: String,
    /// What is in its way.
    pub trouble: Option<String>,
    /// "3 files in 2 pushes, last one 12 s ago".
    pub goes: Option<String>,
}

pub(super) fn said(s: &UiState, on: &Ongoing, now: Instant) -> Said {
    let age = on.last.map(|at| now.saturating_duration_since(at));
    Said {
        what: format!("{} as it changes", doing(s, on)),
        trouble: trouble(s, on),
        goes: goes(on, age.map(ago)),
    }
}

/// `said` as long as it gets while nothing is in its way. Its room goes by
/// this, whatever it says just then: the page stays where it is under it.
pub(super) fn longest(s: &UiState, on: &Ongoing) -> Said {
    let many = Ongoing {
        files: 9_999,
        passes: 9_999,
        last: Some(Instant::now()),
        now: OnNow::Waiting,
        left: 0,
        stuck: 0,
        ..on.clone()
    };
    said(s, &many, Instant::now() + Duration::from_secs(59 * 60))
}

/// "Pushing garden-planner to Laptop", or whose it is where another
/// computer started it.
fn doing(s: &UiState, on: &Ongoing) -> String {
    let peer = peer(s, on.peer);
    let project = s.project(on.project).map_or("a project", |p| &p.name);
    match (on.own(), on.direction) {
        (true, Direction::Push) => format!("Pushing {project} to {peer}"),
        (true, Direction::Pull) => format!("Pulling {project} from {peer}"),
        (false, Direction::Push) => format!("{peer} is pushing {project} here"),
        (false, Direction::Pull) => format!("{peer} is pulling {project} from here"),
    }
}

fn peer(s: &UiState, id: InstanceId) -> &str {
    s.peer(id)
        .map_or("a computer that is no longer paired", |p| &p.peer.name)
}

fn files(n: u64) -> String {
    match n {
        1 => "1 file".into(),
        n => format!("{} files", count(n as usize)),
    }
}

/// "push" or "pull".
fn verb(on: &Ongoing) -> &'static str {
    match on.direction {
        Direction::Push => "push",
        Direction::Pull => "pull",
    }
}

fn trouble(s: &UiState, on: &Ongoing) -> Option<String> {
    let verb = verb(on);
    match on.now {
        OnNow::Offline => {
            return Some(format!(
                "{} can't be reached, trying again",
                peer(s, on.peer)
            ));
        }
        OnNow::Trouble => return Some(format!("the last {verb} failed, trying again")),
        OnNow::Away => return Some("a folder is left out for now".into()),
        _ => {}
    }
    let place = match on.direction {
        Direction::Push => format!("on {}", peer(s, on.peer)),
        Direction::Pull => "here".into(),
    };
    let stuck = (on.stuck > 0).then(|| {
        let what = files(on.stuck);
        format!("{what} couldn't be {verb}ed, trying again")
    });
    let left = (on.left > 0).then(|| format!("{} changed {place}, left alone", files(on.left)));
    let all: Vec<String> = stuck.into_iter().chain(left).collect();
    (!all.is_empty()).then(|| all.join(" · "))
}

fn goes(on: &Ongoing, last: Option<String>) -> Option<String> {
    let moving = match on.direction {
        Direction::Push => "pushing",
        Direction::Pull => "pulling",
    };
    Some(match (on.now, last) {
        (OnNow::Starting, _) => "starting…".into(),
        (OnNow::Moving { files: n, percent }, _) => {
            let part = percent.map(|p| format!(" {p}%")).unwrap_or_default();
            format!("{moving} {}…{part}", files(n))
        }
        (OnNow::GivesWay, _) => "waiting for the transfer that is open here".into(),
        (OnNow::Queues, _) => "waiting for another transfer in the background".into(),
        (_, Some(ago)) => format!("{}, last one {ago}", on.tally()),
        // It may have removed some, of which this computer never hears.
        (OnNow::Waiting, None) if !on.own() && on.direction == Direction::Pull => {
            "no file pulled yet".into()
        }
        (OnNow::Waiting, None) => format!("nothing {}ed yet", verb(on)),
        (OnNow::Offline | OnNow::Trouble | OnNow::Away, None) => return None,
    })
}

/// "just now", "12 s ago", "3 min ago", "2 hours ago".
fn ago(age: Duration) -> String {
    match age.as_secs() {
        0..JUST => "just now".into(),
        secs @ JUST..60 => format!("{secs} s ago"),
        secs @ 60..3600 => format!("{} min ago", secs / 60),
        3600..7200 => "1 hour ago".into(),
        secs => format!("{} hours ago", secs / 3600),
    }
}

/// For how many seconds something went just now.
const JUST: u64 = 5;

/// How long until `ago` reads otherwise.
pub(super) fn reads_so_for(age: Duration) -> Duration {
    let step = match age.as_secs() {
        0..JUST => JUST,
        JUST..60 => 1,
        60..3600 => 60,
        _ => 3600,
    };
    Duration::from_secs((age.as_secs() / step + 1) * step) - age
}

/// The mark of `project` in the list, before the one that its last check
/// for changes gave it.
pub(super) fn mark(
    s: &UiState,
    project: ProjectId,
    pal: &Palette,
    checked: Option<Mark>,
) -> Option<Mark> {
    let on: Vec<&Ongoing> = at(s, project).collect();
    if on.is_empty() {
        return checked;
    }
    let words = on.iter().map(|on| {
        let doing = doing_there(s, on);
        match trouble(s, on) {
            Some(trouble) => format!("{doing} as it changes: {trouble}."),
            None => format!("{doing} as it changes."),
        }
    });
    let mut said = words.collect::<Vec<_>>().join(" ");
    let (mut text, color) = match on.iter().any(|on| on.needs_a_look()) {
        true => (format!("{LOOP}!"), pal.changed),
        false => (LOOP.to_string(), pal.route),
    };
    let mut parts = vec![(text.clone(), color)];
    if let Some(checked) = checked {
        text = format!("{text} {}", checked.text);
        said = format!("{said} {}", checked.said);
        parts.extend(checked.parts);
    }
    Some(Mark { text, parts, said })
}

fn at(s: &UiState, project: ProjectId) -> impl Iterator<Item = &Ongoing> {
    s.continuous.iter().filter(move |on| on.project == project)
}

/// "Pushing to Laptop", where the project's name stands already.
fn doing_there(s: &UiState, on: &Ongoing) -> String {
    let peer = peer(s, on.peer);
    match (on.own(), on.direction) {
        (true, Direction::Push) => format!("Pushing to {peer}"),
        (true, Direction::Pull) => format!("Pulling from {peer}"),
        (false, Direction::Push) => format!("{peer} is pushing here"),
        (false, Direction::Pull) => format!("{peer} is pulling from here"),
    }
}

/// What Home says at `project` of all that are on there, and what is in
/// the way of any of them.
pub(super) fn at_home(s: &UiState, project: ProjectId) -> Option<(String, Option<String>)> {
    let all: Vec<String> = at(s, project).map(|on| doing_there(s, on)).collect();
    let trouble: Vec<String> = at(s, project).filter_map(|on| trouble(s, on)).collect();
    (!all.is_empty()).then(|| {
        let trouble = (!trouble.is_empty()).then(|| trouble.join(" · "));
        (format!("{} as it changes", all.join(" · ")), trouble)
    })
}

/// The line for those that have none of their own, when `shown` have one.
pub(super) fn rest(s: &UiState, shown: usize) -> (String, Option<String>) {
    let hidden = &s.continuous[shown..];
    let words = match shown {
        0 => format!("{} continuous transfers are on", hidden.len()),
        _ => format!("and {} more", hidden.len()),
    };
    let look = hidden.iter().filter(|on| on.needs_a_look()).count();
    let trouble = (look > 0).then(|| match look {
        1 => "1 needs a look".to_string(),
        n => format!("{n} need a look"),
    });
    (words, trouble)
}

/// The window's title, which the taskbar shows while the window is behind
/// others: it starts with what is on.
pub(super) fn title(s: &UiState) -> String {
    match &s.continuous[..] {
        [] => APP.into(),
        [on] => format!("{} · {APP}", doing(s, on)),
        all => format!("{} continuous transfers on · {APP}", all.len()),
    }
}

#[cfg(test)]
#[path = "continuous_words_tests.rs"]
pub(super) mod tests;
