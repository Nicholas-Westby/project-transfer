//! How the words for a program's transfer begin: what came and went in
//! one line, where the folders are, and a note on each thing it did to
//! the project itself. The lists that follow are in `pull_said.rs`.

use super::job::Job;
use super::pull::{Planned, Took};
use super::pull_said::count;
use crate::transfer::{Failed, Summary};
use crate::units::size;

/// The first line of a finished transfer.
pub(super) fn first_line(job: &Job, plan: &Planned, s: &Summary, took: &Took) -> String {
    let (did, project, with) = (capital(job.done()), &job.project_name, job.with());
    let (gone, part) = (took.removed.len() as u64, took.in_part.len() as u64);
    if (s.files, gone, part) == (0, 0, 0) {
        return nothing_came(job, plan, s);
    }
    let mut line = match s.files {
        0 => format!("{did} no files of `{project}` {with}."),
        n => format!(
            "{did} {} ({}) of `{project}` {with}.",
            count(n, "file", "files"),
            size(s.bytes)
        ),
    };
    if gone > 0 {
        line.push_str(&format!(" Removed {}.", count(gone, "item", "items")));
    }
    // "Nothing" would be wrong of a folder that may have lost files.
    if part > 0 {
        let folders = count(part, "folder", "folders");
        line.push_str(&format!(" Could not remove {folders} whole."));
    }
    line + "\n"
}

/// The first line of a transfer that copied no file and took nothing
/// from the computer it writes to, which says why not.
fn nothing_came(job: &Job, plan: &Planned, s: &Summary) -> String {
    let (did, project, with) = (capital(job.done()), &job.project_name, job.with());
    let (verb, to, from) = (job.verb(), job.to(), job.from());
    if plan.idle.is_some() {
        return format!("{did} no files of `{project}` {with}.\n");
    }
    let all_there = plan.left_out.is_empty()
        && plan.skipped.is_empty()
        && plan.left_in_place.is_empty()
        && s.failures.is_empty();
    // "Already matches" would be wrong of a project the pull just made,
    // which it takes in before the first file: also when none came.
    let new = match plan.new_project {
        true => format!(" The project is new on {to}."),
        false => String::new(),
    };
    if !all_there {
        format!("{did} nothing of `{project}` {with}.{new}\n")
    } else if plan.differs {
        format!(
            "{did} no files of `{project}` {with}: only empty folders were missing on {to}, \
             and are made now.{new}\n"
        )
    } else if plan.new_project {
        format!("{did} no files of `{project}` {with}: there were none to {verb}.{new}\n")
    } else if plan.description {
        format!("No files to {verb}: the files of `{project}` on {to} already match {from}'s.\n")
    } else {
        format!("Nothing to {verb}: `{project}` on {to} already matches {from}.\n")
    }
}

/// `word` with its first letter in capitals.
pub(super) fn capital(word: &str) -> String {
    let mut letters = word.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

pub(super) fn places(to: &mut String, job: &Job, plan: &Planned, stopped: bool) {
    let on = match job.pulls() {
        true => String::new(),
        false => format!(" on {}", job.computer_name),
    };
    // A pull records every folder's place as it takes the project in,
    // before the first file. The other computer records each of a push's
    // as the push begins it, which one that stopped may not have.
    let is = match stopped && !job.pulls() {
        true => "goes to",
        false => "is at",
    };
    for (folder, path) in &plan.folders {
        to.push_str(&format!("Folder `{folder}` {is} {path}{on}\n"));
    }
}

/// A line for each thing the pull did to the project itself. `failed` is
/// what a finished pull could not do. A pull that stopped has none: the
/// project is matched and taken in before the first file, and nothing
/// tells whether the stop came before that or after, so each is said as
/// something that may be.
pub(super) fn notes(to: &mut String, job: &Job, plan: &Planned, failed: Option<&Failed>) {
    let (name, project) = (&job.computer_name, &job.project_name);
    let (dest, source) = (job.to(), job.from());
    if plan.matched {
        to.push_str(&match failed {
            Some(_) => format!(
                "Note: `{project}` on {name} was matched with the project of that name on this \
                 computer. They are one project now.\n"
            ),
            None => format!(
                "Note: `{project}` on {name} may have been matched with the project of that \
                 name on this computer. If it was, they are one project now.\n"
            ),
        });
    }
    if plan.description {
        let has = if failed.is_some() { "has" } else { "may have" };
        to.push_str(&format!(
            "Note: `{project}` on {dest} {has} the description from {source} now.\n"
        ));
    }
    for (folder, path) in &plan.claimed {
        let was = format!("Note: {path} was on {dest} already, with files in it, and");
        to.push_str(&match failed {
            None => format!("{was} may be the project's folder `{folder}` now.\n"),
            Some(_) if plan.idle.is_some() => format!(
                "{was} is the project's folder `{folder}` now. Only the files asked for were \
                 written there.\n"
            ),
            Some(failed) => {
                // What a failure kept was neither replaced nor removed.
                let except = match failed.in_folder(folder) {
                    true => ", except what `stderr` names",
                    false => "",
                };
                format!(
                    "{was} is the project's folder `{folder}` now. What differed from {source}'s \
                     copy was replaced, and what {source} doesn't have was removed{except}.\n"
                )
            }
        });
    }
}
