//! A program's pull or push in words, for a program that only prints what
//! it gets: what came, where it is, what it removed, what it replaced or
//! removed with no record that the computer it came from ever had the
//! copy it wrote over, and everything that didn't come, each with its
//! reason. How it begins is in `pull_notes.rs`, and the answer itself in
//! `pull.rs`.

use super::job::Job;
use super::pull::{Gone, LISTED, Planned, Took};
use super::pull_notes::{first_line, notes, places};
use crate::net::Place;
use crate::plain::line;
use crate::transfer::{OnlyHere, Summary};

/// What the answer's `stdout` and `stderr` say.
#[derive(Default)]
pub(super) struct Said {
    pub(super) stdout: String,
    pub(super) stderr: String,
    /// A list was longer than `LISTED`, and says how much longer.
    pub(super) cut: bool,
}

impl Said {
    pub(super) fn of(job: &Job, plan: &Planned, s: &Summary, took: &Took) -> Said {
        let (name, project) = (&job.computer_name, &job.project_name);
        let (dest, source) = (job.to(), job.from());
        let mut said = Said::default();
        let out = &mut said.stdout;
        out.push_str(&first_line(job, plan, s, took));
        places(out, job, plan, false);
        notes(out, job, plan, Some(&took.failed));
        let mut cut = section(
            out,
            &format!("Removed from {dest}, as {source} doesn't have them:"),
            gone(&took.removed, source),
        );
        cut |= section(
            out,
            "Could not remove these folders whole, and some of what was in them may be gone:",
            gone(&took.in_part, source),
        );
        let taken = took.only_here.iter().map(|o| only_here(o, true));
        cut |= section(
            out,
            &format!("Replaced or removed, with no record that {source} ever had {dest}'s copy:"),
            taken.collect(),
        );
        for l in &plan.left_out {
            out.push_str(&format!("Left out folder `{}`: {}\n", l.name, l.reason));
        }
        let reasons = |all: &[(String, String)]| {
            let lines = all
                .iter()
                .map(|(rel, why)| format!("  {}: {why}", line(rel)));
            lines.collect::<Vec<_>>()
        };
        let items = count(plan.skipped.len() as u64, "item", "items");
        cut |= section(
            out,
            &format!("Skipped {items} that {dest} can't hold:"),
            reasons(&plan.skipped),
        );
        let n = plan.left_in_place.len() as u64;
        let (items, them) = (
            count(n, "item", "items"),
            if n == 1 { "it" } else { "them" },
        );
        cut |= section(
            out,
            &format!("Left {items} in place on {dest}, though {source} doesn't have {them}:"),
            reasons(&plan.left_in_place),
        );
        match &plan.idle {
            None => cut |= ignored(out, job, plan),
            Some(idle) => {
                let paths = idle.iter().map(|p| format!("  {}", line(p)));
                let heading = format!(
                    "Nothing to {} at these paths. Each is the same on both computers, left out by \
                     the ignore list, or not on {source}:",
                    job.verb()
                );
                cut |= section(out, &heading, paths.collect());
            }
        }
        if plan.pulls_no_folder() {
            said.stderr.push_str(&format!(
                "None of the folders of `{project}` could be {}. The reasons are above.\n",
                job.done()
            ));
        }
        let failures = s.failures.iter().map(|f| {
            let on = match f.place {
                Place::Here => "on this computer".to_string(),
                Place::Peer => format!("on {name}"),
                Place::Connection => format!("in the connection to {name}"),
            };
            let path = line(&format!("{}/{}", f.folder, f.rel));
            format!("  {path}: {} ({on})", one_line(&f.why))
        });
        let items = count(s.failures.len() as u64, "item", "items");
        cut |= section(
            &mut said.stderr,
            &format!("Could not copy or remove {items}:"),
            failures.collect(),
        );
        said.cut = cut;
        said
    }

    /// What a transfer that stopped on the way still says: where its
    /// folders are, what it may have done to the project, and all it had
    /// set out to take from the computer it writes to, as nothing tells
    /// how far it came.
    pub(super) fn stopped(job: &Job, plan: &Planned) -> Said {
        let (dest, source) = (job.to(), job.from());
        let mut said = Said::default();
        let out = &mut said.stdout;
        places(out, job, plan, true);
        notes(out, job, plan, None);
        // No failure is known, so this is all of each list.
        let none = Summary::default();
        let took = plan.took(&none);
        said.cut = section(
            out,
            &format!(
                "It had set out to remove these from {dest}, as {source} doesn't have them, \
                 and may have removed some:"
            ),
            gone(&took.removed, source),
        );
        let taken = took.only_here.iter().map(|o| only_here(o, false));
        said.cut |= section(
            out,
            &format!(
                "It had set out to replace or remove these, with no record that {source} ever \
                 had {dest}'s copy, and may have:"
            ),
            taken.collect(),
        );
        said
    }
}

/// A line for each thing the pull took away, or could only take in part,
/// or for a pull that stopped, set out to take.
fn gone(all: &[(&Gone, Option<&str>)], name: &str) -> Vec<String> {
    let line = |(gone, by): &(&Gone, Option<&str>)| match by {
        Some(by) => format!("  {}: {name} has {by} of that name", line(&gone.named())),
        None => format!("  {}", line(&gone.named())),
    };
    all.iter().map(line).collect()
}

/// A path only this computer had, and what became of it or, for a pull
/// that stopped, was to become of it.
fn only_here(o: &OnlyHere, done: bool) -> String {
    let slash = if o.is_dir { "/" } else { "" };
    let fate = match (o.in_part, o.removed, done) {
        (true, ..) => "some of what was in it may be gone",
        (false, true, true) => "removed",
        (false, false, true) => "replaced",
        (false, true, false) => "to be removed",
        (false, false, false) => "to be replaced",
    };
    format!(
        "  {}: {fate}",
        line(&format!("{}/{}{slash}", o.folder, o.rel))
    )
}

/// Says what this computer's ignore list left out on the computer the
/// files come from, if anything. A program that came for what a command
/// there just made would look for it in vain otherwise: nothing ignored
/// shows as a change. Returns whether the list of folders was cut.
fn ignored(to: &mut String, job: &Job, plan: &Planned) -> bool {
    let (folders, files) = (plan.ignored.len() as u64, plan.ignored_files);
    if folders + files == 0 {
        return false;
    }
    let mut what = Vec::new();
    if folders > 0 {
        what.push(count(folders, "folder", "folders"));
    }
    if files > 0 {
        what.push(count(files, "file", "files"));
    }
    let them = if folders + files == 1 { "it" } else { "them" };
    // Folders are named below; a scan only counts the files.
    let end = if folders > 0 { ':' } else { '.' };
    let (verb, done, source) = (job.verb(), job.done(), job.from());
    to.push_str(&format!(
        "Not compared or {done}, as this computer's ignore list leaves {them} out: {} on \
         {source}. To {verb} {them}, change the ignore list in Project Transfer's Settings on \
         this computer, or {verb} in its window with Send everything ticked{end}\n",
        what.join(" and ")
    ));
    let lines = plan.ignored.iter().map(|dir| format!("  {}", line(dir)));
    list(to, lines.collect())
}

/// `heading` and under it `lines`, where there are any. Returns whether
/// the list was cut.
fn section(to: &mut String, heading: &str, lines: Vec<String>) -> bool {
    if lines.is_empty() {
        return false;
    }
    to.push_str(heading);
    to.push('\n');
    list(to, lines)
}

/// Adds up to `LISTED` of `lines` to `to`, then how many more there are.
/// Returns whether any were left off.
fn list(to: &mut String, lines: Vec<String>) -> bool {
    for line in lines.iter().take(LISTED) {
        to.push_str(line);
        to.push('\n');
    }
    let more = lines.len().saturating_sub(LISTED);
    if more > 0 {
        to.push_str(&format!("  and {more} more\n"));
    }
    more > 0
}

/// An error's words on one line: each failure has a line of its own.
fn one_line(why: &str) -> String {
    why.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn count(n: u64, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}
