//! How a pull's words begin: what came and went in one line, where the
//! folders are, and a note on each thing the pull did to the project
//! itself. The lists that follow are in `pull_said.rs`.

use super::commands::Offered;
use super::pull::{Planned, Took};
use super::pull_said::count;
use crate::transfer::{Failed, Summary};
use crate::units::size;

/// The first line of a finished pull.
pub(super) fn first_line(cmd: &Offered, plan: &Planned, s: &Summary, took: &Took) -> String {
    let (name, project) = (&cmd.computer_name, &cmd.command.project_name);
    let (gone, part) = (took.removed.len() as u64, took.in_part.len() as u64);
    if (s.files, gone, part) == (0, 0, 0) {
        return nothing_came(cmd, plan, s);
    }
    let mut line = match s.files {
        0 => format!("Pulled no files of `{project}` from {name}."),
        n => format!(
            "Pulled {} ({}) of `{project}` from {name}.",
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

/// The first line of a pull that copied no file and took nothing from
/// this computer, which says why not.
fn nothing_came(cmd: &Offered, plan: &Planned, s: &Summary) -> String {
    let (name, project) = (&cmd.computer_name, &cmd.command.project_name);
    let all_there = plan.left_out.is_empty()
        && plan.skipped.is_empty()
        && plan.left_in_place.is_empty()
        && s.failures.is_empty();
    // "Already matches" would be wrong of a project the pull just made,
    // which it takes in before the first file: also when none came.
    let new = match plan.new_project {
        true => " The project is new on this computer.",
        false => "",
    };
    if !all_there {
        format!("Pulled nothing of `{project}` from {name}.{new}\n")
    } else if plan.differs {
        format!(
            "Pulled no files of `{project}` from {name}: only empty folders were missing on \
             this computer, and are made now.{new}\n"
        )
    } else if plan.new_project {
        format!("Pulled no files of `{project}` from {name}: there were none to pull.{new}\n")
    } else if plan.description {
        format!(
            "No files to pull: the files of `{project}` on this computer already match \
             {name}'s.\n"
        )
    } else {
        format!("Nothing to pull: `{project}` on this computer already matches {name}.\n")
    }
}

pub(super) fn places(to: &mut String, plan: &Planned) {
    for (folder, path) in &plan.folders {
        to.push_str(&format!("Folder `{folder}` is at {path}\n"));
    }
}

/// A line for each thing the pull did to the project itself. `failed` is
/// what a finished pull could not do. A pull that stopped has none: the
/// project is matched and taken in before the first file, and nothing
/// tells whether the stop came before that or after, so each is said as
/// something that may be.
pub(super) fn notes(to: &mut String, cmd: &Offered, plan: &Planned, failed: Option<&Failed>) {
    let (name, project) = (&cmd.computer_name, &cmd.command.project_name);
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
            "Note: `{project}` on this computer {has} the description from {name} now.\n"
        ));
    }
    for (folder, path) in &plan.claimed {
        let was = format!("Note: {path} was on this computer already, with files in it, and");
        to.push_str(&match failed {
            None => format!("{was} may be the project's folder `{folder}` now.\n"),
            Some(failed) => {
                // What a failure kept was neither replaced nor removed.
                let except = match failed.in_folder(folder) {
                    true => ", except what `stderr` names",
                    false => "",
                };
                format!(
                    "{was} is the project's folder `{folder}` now. What differed from {name}'s \
                     copy was replaced, and what {name} doesn't have was removed{except}.\n"
                )
            }
        });
    }
}
