//! What a check for changes found, in words: the mark on a starred
//! project's row in the list, the sentence above its transfer buttons, and
//! which way to go (`changes` draws them).

use super::theme::Palette;
use super::widgets::{plural, this_computer};
use crate::core::{Checked, UiState};
use crate::model::{Permissions, ProjectId};
use crate::transfer::check::{Found, Newer, Side};
use egui::Color32;

/// What a starred project's row in the list carries once it was checked.
pub struct Mark {
    /// "←4 →1": files changed on the other computer and on this one; "✓"
    /// when the copies match, "!" when they couldn't be compared.
    pub text: String,
    /// `text` by whose change each part is, in that computer's colour.
    pub parts: Vec<(String, Color32)>,
    /// The same as a sentence, for the tooltip and screen readers.
    pub said: String,
}

impl Mark {
    /// One of a single colour.
    pub fn plain(text: impl Into<String>, color: Color32, said: impl Into<String>) -> Mark {
        let text = text.into();
        Mark {
            parts: vec![(text.clone(), color)],
            text,
            said: said.into(),
        }
    }
}

/// `project`'s mark in the list, when it has one: that a continuous push or
/// pull is on, and what a check found.
pub fn mark(s: &UiState, project: ProjectId, pal: &Palette) -> Option<Mark> {
    let checked = checked_mark(s, project, pal);
    super::continuous_words::mark(s, project, pal, checked)
}

fn checked_mark(s: &UiState, project: ProjectId, pal: &Palette) -> Option<Mark> {
    let checked = shown(s, project)?;
    let peer = s.selected_peer.and_then(|id| s.peer(id))?;
    let name = &peer.peer.name;
    let own = apart(checked);
    let both = checked.list.both.len();
    let one = |text: &str, color| vec![(text.to_string(), color)];
    let mut parts = match &checked.found {
        Ok(Found::Same) => one("✓", pal.muted()),
        Ok(Found::Newer(n)) => {
            let n = match &own {
                Some(Found::Newer(own)) => own,
                _ => n,
            };
            let [here, there] = arrows(n);
            let mut parts = vec![(here, pal.here), (there, pal.there)];
            parts.retain(|(t, _)| !t.is_empty());
            // With changes on a side too, the sentence alone has it: a
            // longer mark would cut the project's name.
            if both > 0 && parts.is_empty() {
                parts = one(&format!("{both} both"), pal.changed);
            }
            parts
        }
        Ok(Found::NotThere { files }) => one(&count("→", *files, true), pal.here),
        Err(_) => one("!", pal.muted()),
    };
    let said = match &checked.found {
        Ok(found) => told(checked, found, name),
        Err(_) => format!("Couldn't check for changes with {name}."),
    };
    // Offline, the mark is what the last check found, which may be old.
    if !peer.online {
        parts.iter_mut().for_each(|(_, c)| *c = pal.muted());
    }
    let words: Vec<&str> = parts.iter().map(|(t, _)| t.as_str()).collect();
    Some(Mark {
        text: words.join(" "),
        parts,
        said,
    })
}

/// What `c` found, without the files both computers changed, which it
/// counts for the side whose copy is later. None where there are none.
fn apart(c: &Checked) -> Option<Found> {
    let (Ok(Found::Newer(n)), counts) = (&c.found, c.counts()?) else {
        return None;
    };
    (counts.both > 0).then_some(Found::Newer(Newer {
        here: counts.here,
        there: counts.there,
        description: n.description,
    }))
}

/// " 1 file changed on both.", after `summary` of `apart`.
fn on_both(c: &Checked) -> String {
    match c.list.both.len() as u64 {
        0 => String::new(),
        n => format!(" {} changed on both.", plural(n, "file", "files")),
    }
}

/// `summary` with what both changed apart.
pub fn told(c: &Checked, found: &Found, peer: &str) -> String {
    let Some(own) = apart(c) else {
        return summary(found, peer);
    };
    match sides(&own) {
        (false, false) => on_both(c).trim_start().to_string(),
        _ => summary(&own, peer) + &on_both(c),
    }
}

/// The latest check of `project`, while checks are on and it is starred.
fn shown(s: &UiState, project: ProjectId) -> Option<&Checked> {
    let covered = s.me.checks(project);
    s.changes.checked.get(&project).filter(|_| covered)
}

/// "→1" and "←4": changed here, then on the other computer, as push comes
/// before pull everywhere.
fn arrows(n: &Newer) -> [String; 2] {
    [
        count("→", n.here, n.description == Some(Side::Here)),
        count("←", n.there, n.description == Some(Side::There)),
    ]
}

/// `arrow` and how many files, or the arrow alone when only the
/// description changed.
fn count(arrow: &str, files: u64, description: bool) -> String {
    match (files, description) {
        (0, false) => String::new(),
        (0, true) => arrow.to_string(),
        (n, _) => format!("{arrow}{n}"),
    }
}

/// Whether something changed (here, there).
fn sides(found: &Found) -> (bool, bool) {
    match found {
        Found::Same => (false, false),
        Found::NotThere { .. } => (true, false),
        Found::Newer(n) => (
            n.here > 0 || n.description == Some(Side::Here),
            n.there > 0 || n.description == Some(Side::There),
        ),
    }
}

/// What a check found, as one sentence about `peer`.
pub fn summary(found: &Found, peer: &str) -> String {
    let n = match found {
        Found::Same => return format!("Up to date with {peer}."),
        Found::NotThere { .. } => return format!("{peer} doesn't have this project yet."),
        Found::Newer(n) => n,
    };
    let side = |files: u64, description: bool| {
        let mut what = Vec::new();
        if files > 0 {
            what.push(plural(files, "file", "files"));
        }
        if description {
            what.push("the description".to_string());
        }
        what.join(" and ")
    };
    let here = side(n.here, n.description == Some(Side::Here));
    let there = side(n.there, n.description == Some(Side::There));
    let me = this_computer();
    let text = match (here.is_empty(), there.is_empty()) {
        (true, true) => return format!("Up to date with {peer}."),
        (false, true) => format!("{here} changed on {me}."),
        (true, false) => format!("{there} changed on {peer}."),
        (false, false) => format!("{here} changed on {me} and {there} on {peer}."),
    };
    let mut chars = text.chars();
    chars
        .next()
        .map_or(text.clone(), |c| c.to_uppercase().chain(chars).collect())
}

/// Which way to go, of the ways `may`, what `peer` lets this computer do,
/// allows.
pub fn advice(found: &Found, peer: &str, may: Permissions) -> Option<String> {
    let (here, there) = sides(found);
    let push = here && may.may_push_to_me;
    let pull = there && may.may_pull_from_me;
    Some(match (pull, push) {
        // A preview leaves unticked what would overwrite changes on the
        // computer it writes to, so pulling first loses nothing here.
        (true, true) => "Pull, then push, to bring both up to date.".into(),
        (true, false) => "Pull to bring the changes here.".into(),
        (false, true) if matches!(found, Found::NotThere { .. }) => "Push to send it there.".into(),
        (false, true) => format!("Push to send the changes to {peer}."),
        (false, false) => return None,
    })
}

/// "next check in 12 min", after the last check's age above the transfer
/// buttons. To the nearest minute, so a fresh 15-minute wait reads 15, and
/// from an hour on to the nearest hour.
pub fn next_check(now_ms: i64, next_ms: i64) -> String {
    let ms = next_ms.saturating_sub(now_ms).max(0);
    let when = if ms < 60_000 {
        "under a minute".to_string()
    } else {
        match ms.saturating_add(30_000) / 60_000 {
            m @ ..60 => format!("{m} min"),
            m => match (m + 30) / 60 {
                1 => "1 hour".into(),
                h => format!("{h} hours"),
            },
        }
    };
    format!("next check in {when}")
}

#[cfg(test)]
#[path = "changes_words_tests.rs"]
mod tests;
