//! What a compare found, as the control API answers it: the files each
//! computer changed since their last transfer, and what a push or a pull
//! through the API would do to them, in JSON and in words.

use super::pull::LISTED;
use crate::model::{InstanceId, ProjectId};
use crate::plain::line;
use crate::transfer::changed::Edits;
use crate::transfer::check::Side;
use crate::transfer::compare::Compared;
use serde_json::{Value, json};
use std::time::Duration;

/// The compare, as its answer names it.
pub struct Named<'a> {
    pub computer: InstanceId,
    pub computer_name: &'a str,
    /// The id both computers have for the project once a transfer has
    /// matched them.
    pub project: ProjectId,
    pub project_name: &'a str,
    /// Whether the other computer lets this one push the project, and pull
    /// it, as it said just now.
    pub push: bool,
    pub pull: bool,
}

const NO_RECORD: &str = "Note: There's no record of what both computers held after a transfer \
                         between them, so where two copies of a file differ, the later one \
                         counts as changed, and a file one computer lacks counts as added on \
                         the other, though the first may have removed it.\n";

pub fn answer(n: &Named, found: &Compared, took: Duration) -> Value {
    let (stdout, cut) = said(n, found);
    let p = &found.paths;
    let first = |l: &[String]| l.iter().take(LISTED).cloned().collect::<Vec<_>>();
    let side = |e: &Edits, description: bool| {
        json!({
            "count": e.count(),
            "added": first(&e.added),
            "changed": first(&e.changed),
            "removed": first(&e.removed),
            "description": description,
        })
    };
    let all = [&p.here, &p.there];
    let long = all
        .iter()
        .flat_map(|e| [&e.added, &e.changed, &e.removed])
        .chain([&p.on_both])
        .any(|l| l.len() > LISTED);
    json!({
        "computer": n.computer_name,
        "computer_id": n.computer,
        "project": n.project_name,
        "project_id": n.project,
        "here": found.here,
        "there": found.there,
        "push": n.push,
        "pull": n.pull,
        "same": same(found),
        "changed_here": side(&p.here, found.description == Some(Side::Here)),
        "changed_there": side(&p.there, found.description == Some(Side::There)),
        "changed_on_both": first(&p.on_both),
        "recorded": found.recorded,
        "unrecorded": found.unrecorded,
        "truncated": cut || long,
        "stdout": stdout,
        "duration_ms": crate::units::millis(took),
    })
}

/// Whether both computers hold the same files and description.
pub fn same(found: &Compared) -> bool {
    let p = &found.paths;
    found.here
        && found.there
        && p.here.count() == 0
        && p.there.count() == 0
        && p.on_both.is_empty()
        && found.description.is_none()
}

/// What `found` says, in words, and whether a list was cut.
fn said(n: &Named, found: &Compared) -> (String, bool) {
    let names = Copies {
        project: n.project_name,
        here: HERE,
        there: n.computer_name,
    };
    if !found.here {
        let (name, p) = (n.computer_name, &found.paths);
        let mut out = format!(
            "This computer doesn't have `{}` yet. A pull would bring {} from {name}.\n",
            n.project_name,
            sent(p.there.count())
        );
        let cut = side(&mut out, &format!("On {name}:"), &p.there);
        return (out, cut);
    }
    let (mut out, cut) = names.listed(found);
    if found.there && !same(found) {
        advice(&mut out, n, found);
    }
    out.push_str(names.note(found));
    (out, cut)
}

/// What the window's user and a program here call this computer.
pub const HERE: &str = "this computer";

/// The two copies of a project that is on this computer, by the names of
/// the computers they are on.
pub struct Copies<'a> {
    pub project: &'a str,
    pub here: &'a str,
    pub there: &'a str,
}

impl Copies<'_> {
    /// How they differ, file by file, and whether a list was cut.
    pub fn listed(&self, found: &Compared) -> (String, bool) {
        let (here, there, p) = (self.here, self.there, &found.paths);
        let mut out = self.summed(found);
        if same(found) {
            return (out, false);
        }
        let mut cut = side(&mut out, &format!("On {here}:"), &p.here);
        cut |= side(&mut out, &format!("On {there}:"), &p.there);
        if !p.on_both.is_empty() {
            out.push_str("Changed on both computers, each listed above where its copy is later:\n");
            cut |= list(
                &mut out,
                p.on_both.iter().map(|x| format!("  {}", line(x))).collect(),
            );
        }
        (out, cut)
    }

    /// The first line of that, which names no file.
    pub fn summed(&self, found: &Compared) -> String {
        let (project, here, there) = (self.project, self.here, self.there);
        if same(found) {
            return format!("`{project}` on {here} matches the copy on {there}.\n");
        }
        match found.there {
            true => first_line((here, there), found),
            false => format!(
                "{there} doesn't have `{project}` yet. A push would send it {}.\n",
                sent(found.paths.here.count())
            ),
        }
    }

    /// What to know of it where nothing says who changed what.
    pub fn note(&self, found: &Compared) -> &'static str {
        let sure = found.recorded && found.unrecorded == 0;
        match sure || same(found) || !found.there {
            true => "",
            false => NO_RECORD,
        }
    }
}

/// "Changed since the last transfer between them: 1 file on this
/// computer, and 3 files and the description on Desk."
fn first_line((here_is, there_is): (&str, &str), found: &Compared) -> String {
    let part = |count: usize, description: bool| {
        let mut what = Vec::new();
        if count > 0 {
            what.push(files(count));
        }
        if description {
            what.push("the description".to_string());
        }
        match what.is_empty() {
            true => "nothing".to_string(),
            false => what.join(" and "),
        }
    };
    let p = &found.paths;
    let here = part(p.here.count(), found.description == Some(Side::Here));
    let there = part(p.there.count(), found.description == Some(Side::There));
    let what = match found.recorded {
        true => "Changed since the last transfer between them",
        false => "Differences, each counted where its copy is later",
    };
    format!("{what}: {here} on {here_is}, and {there} on {there_is}.\n")
}

/// What a pull and a push through the API would do: each is whole, so it
/// undoes what changed on the computer it goes to.
fn advice(out: &mut String, n: &Named, found: &Compared) {
    let name = n.computer_name;
    let p = &found.paths;
    let (here, there) = (p.here.count(), p.there.count());
    let edited = |side| found.description == Some(side);
    let mut way = |allowed: bool, verb: &str, parts: Vec<String>, refused: String| {
        if !allowed {
            out.push_str(&refused);
        } else if !parts.is_empty() {
            out.push_str(&format!("A {verb} would {}.\n", parts.join(" and ")));
        }
    };
    let mut pull = Vec::new();
    if there > 0 || edited(Side::There) {
        pull.push(format!("bring the changes on {name} here"));
    }
    if here > 0 {
        pull.push(format!("undo the {} changed on this computer", files(here)));
    }
    let no_pull = format!("{name} doesn't let this computer pull it.\n");
    way(n.pull, "pull", pull, no_pull);
    let mut push = Vec::new();
    if here > 0 || edited(Side::Here) {
        push.push("send the changes on this computer".to_string());
    }
    if there > 0 {
        push.push(format!("undo the {} changed on {name}", files(there)));
    }
    let no_push = format!("{name} doesn't let this computer push to it.\n");
    way(n.push, "push", push, no_push);
    if here > 0 && there > 0 {
        out.push_str(
            "To keep the changes on both computers, name the files that should go with `files` in \
             /v1/transfer, or transfer in Project Transfer's window, where each line can be \
             looked over and unticked first.\n",
        );
    }
}

/// Adds `heading` and each of `edits` with what was done to it, in path
/// order. Returns whether the list was cut.
fn side(out: &mut String, heading: &str, edits: &Edits) -> bool {
    if edits.count() == 0 {
        return false;
    }
    let mut lines: Vec<(&String, &str)> = Vec::new();
    lines.extend(edits.added.iter().map(|p| (p, "added")));
    lines.extend(edits.changed.iter().map(|p| (p, "changed")));
    lines.extend(edits.removed.iter().map(|p| (p, "removed")));
    lines.sort();
    out.push_str(heading);
    out.push('\n');
    list(
        out,
        lines
            .iter()
            .map(|(p, what)| format!("  {}: {what}", line(p)))
            .collect(),
    )
}

/// Adds up to `LISTED` of `lines` to `out`, then how many more there are.
/// Returns whether any were left off.
fn list(out: &mut String, lines: Vec<String>) -> bool {
    for line in lines.iter().take(LISTED) {
        out.push_str(line);
        out.push('\n');
    }
    let more = lines.len().saturating_sub(LISTED);
    if more > 0 {
        out.push_str(&format!("  and {more} more\n"));
    }
    more > 0
}

/// "the project, with no files", "1 file", "12 files": what a transfer of
/// a project new to the other computer would send.
fn sent(n: usize) -> String {
    match n {
        0 => "the project, with no files".into(),
        n => files(n),
    }
}

fn files(n: usize) -> String {
    match n {
        1 => "1 file".into(),
        n => format!("{n} files"),
    }
}

#[cfg(test)]
#[path = "compare_said_tests.rs"]
mod tests;
