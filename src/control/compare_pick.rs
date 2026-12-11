//! Which project a compare a program asked for names, on either computer,
//! and whether the other computer lets this one look at it: wherever it
//! lets this one push the project or pull it, as `GET /v1/projects` says.

use super::commands::names;
use super::http::Reply;
use super::projects::{Computer, Paired, paired, ways};
use super::transfer_pick::is_id;
use crate::model::Project;

/// The project a compare names, and the ways a transfer of it may go.
pub struct Picked<'a> {
    pub project: Paired<'a>,
    pub push: bool,
    pub pull: bool,
}

/// The project `given` names, by its name or either computer's id for
/// it, or what to tell the program instead.
pub fn pick<'a>(given: &str, here: &'a [Project], c: &Computer<'a>) -> Result<Picked<'a>, Reply> {
    let (given, name) = (given.trim(), c.name);
    let fits =
        |p: &Paired| names(given, p.name, p.id) || p.mine.is_some_and(|m| is_id(given, m.id));
    let mut found: Vec<Paired> = paired(here, c.projects).into_iter().filter(fits).collect();
    let project = match found.len() {
        1 => found.remove(0),
        0 => {
            return Err(Reply::error(
                404,
                format!(
                    "Neither this computer nor {name} has a project `{given}`. GET /v1/projects \
                     lists the ones there are."
                ),
            ));
        }
        _ => {
            return Err(Reply::error(
                409,
                format!(
                    "This computer and {name} have more than one project named `{given}` \
                     between them. Give the project's id instead: GET /v1/projects lists them."
                ),
            ));
        }
    };
    let (push, pull) = ways(&project, c);
    if !push && !pull {
        return Err(Reply::error(403, refused(&project, name)));
    }
    Ok(Picked {
        project,
        push,
        pull,
    })
}

/// Why `p` wasn't compared: the other computer lets it go neither way.
fn refused(p: &Paired, name: &str) -> String {
    let project = p.name;
    let pull_files = "or to add Pull files to the project and tick this computer for it";
    match (p.mine.is_some(), p.there) {
        (true, false) => format!(
            "{name} doesn't have `{project}`, and doesn't let this computer push to it, so \
             there is nothing to compare. Ask its user to tick \"Can push to this computer\" \
             for this computer in Project Transfer there."
        ),
        (false, _) => format!(
            "This computer doesn't have `{project}`, and {name} doesn't let this computer pull \
             it, so there is nothing to compare. Ask its user to tick \"Can pull from this \
             computer\" for this computer in Project Transfer there, {pull_files}."
        ),
        (true, true) => format!(
            "{name} lets this computer neither push `{project}` to it nor pull it, so the two \
             copies weren't compared. Ask its user to tick \"Can push to this computer\" or \
             \"Can pull from this computer\" for this computer in Project Transfer there, \
             {pull_files}."
        ),
    }
}

#[cfg(test)]
#[path = "compare_pick_tests.rs"]
mod tests;
