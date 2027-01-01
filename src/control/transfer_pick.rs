//! Which paired computer and project a pull or push a program asked for
//! names, and whether that computer lets this one: worked out before
//! anything is compared, so the program hears at once what is wrong. The
//! other computer holds the transfer to what it allows all the same.

use super::commands::names;
use super::http::Reply;
use super::job::Job;
use super::transfer_body::TransferBody;
use crate::model::{Direction, Peer, Permissions, Project, ProjectId};
use crate::protocol::ProjectSummary;
use crate::transfer::{TransferRequest, link};

/// The paired computer `given` names, by its name or its id: the only
/// one there is when the program names none.
pub fn computer<'a>(peers: &'a [Peer], given: Option<&str>) -> Result<&'a Peer, Reply> {
    let list = || {
        let all: Vec<&str> = peers.iter().map(|p| p.name.as_str()).collect();
        all.join(", ")
    };
    let Some(given) = given else {
        return match peers {
            [one] => Ok(one),
            [] => Err(unpaired()),
            _ => Err(Reply::error(
                400,
                format!(
                    "Say which computer with \"computer\", by its name or id: this computer is \
                     paired with {}.",
                    list()
                ),
            )),
        };
    };
    let found: Vec<&Peer> = peers
        .iter()
        .filter(|p| names(given, &p.name, p.id))
        .collect();
    match found[..] {
        [one] => Ok(one),
        [] if peers.is_empty() => Err(unpaired()),
        [] => Err(Reply::error(
            404,
            format!(
                "This computer isn't paired with a computer named `{}`. It is paired with {}.",
                given.trim(),
                list()
            ),
        )),
        _ => Err(Reply::error(
            409,
            format!(
                "This computer is paired with more than one computer named `{}`. Give the \
                 computer's id instead: GET /v1/projects lists them.",
                given.trim()
            ),
        )),
    }
}

fn unpaired() -> Reply {
    Reply::error(
        404,
        "This computer isn't paired with any computer. Pair one in the Project Transfer \
         window first.",
    )
}

/// What the other computer said of itself just now, which a transfer
/// goes by.
pub struct There<'a> {
    pub allows: Permissions,
    pub projects: &'a [ProjectSummary],
    /// The projects it lets this computer pull through `Pull files`,
    /// whatever `allows` says.
    pub pull_offers: &'a [ProjectId],
    pub push_offers: &'a [ProjectId],
    /// The projects it made as this computer proposed them: its id for each,
    /// which the program was told, and the name that was proposed.
    pub made: &'a [(ProjectId, String)],
}

/// The transfer `ask` names with `peer`, and how its answer names it, or
/// what to tell the program instead.
pub fn project(
    ask: &TransferBody,
    peer: &Peer,
    here: &[Project],
    there: &There,
) -> Result<(Job, TransferRequest), Reply> {
    let given = ask.project.trim();
    let name = &peer.name;
    // A project matched by name with one there answers to either id.
    let theirs_for = |p: &Project| link::counterpart(here, p, there.projects);
    let (project, project_name, req_project) = match ask.direction {
        Direction::Push => {
            let fits = |p: &&Project| {
                names(given, &p.name, p.id) || theirs_for(p).is_some_and(|t| is_id(given, t))
            };
            let found: Vec<&Project> = here.iter().filter(fits).collect();
            let p = one(&found, || {
                (
                    format!("There is no project `{given}` on this computer."),
                    format!("This computer has more than one project named `{given}`."),
                )
            })?;
            if !there.allows.may_push_to_me
                && !there.push_offers.contains(&theirs_for(p).unwrap_or(p.id))
            {
                return Err(refused(format!(
                    "{name} doesn't let this computer push to it, so nothing was pushed. Ask its \
                     user to tick \"Can push to this computer\" for this computer in Project \
                     Transfer there."
                )));
            }
            (theirs_for(p).unwrap_or(p.id), p.name.clone(), p.id)
        }
        Direction::Pull => {
            let mine = |t: &ProjectSummary| {
                let mut ours = here.iter().filter(|p| theirs_for(p) == Some(t.id));
                ours.any(|p| is_id(given, p.id))
            };
            let fits = |t: &&ProjectSummary| names(given, &t.name, t.id) || mine(t);
            let found: Vec<&ProjectSummary> = there.projects.iter().filter(fits).collect();
            let t = one(&found, || {
                (
                    format!("{name} has no project `{given}`."),
                    format!("{name} has more than one project named `{given}`."),
                )
            })?;
            if !there.allows.may_pull_from_me && !there.pull_offers.contains(&t.id) {
                return Err(refused(format!(
                    "{name} doesn't let this computer pull `{}` from it, so nothing was pulled. \
                     Ask its user to tick \"Can pull from this computer\" for this computer in \
                     Project Transfer there, or to add Pull files to the project and tick this \
                     computer for it.",
                    t.name
                )));
            }
            let mine = link::here_for(here, there.projects, t.id);
            (t.id, t.name.clone(), mine)
        }
    };
    let mine = here.iter().find(|p| p.id == req_project);
    if let Some(reply) =
        mine.and_then(|p| gone_to_another(given, name, there.made, p, "transferred"))
    {
        return Err(reply);
    }
    let job = Job {
        direction: ask.direction,
        computer: peer.id,
        computer_name: name.clone(),
        project,
        project_name,
        command: None,
    };
    let req = TransferRequest {
        peer: peer.id,
        project: req_project,
        direction: ask.direction,
        send_everything: false,
        only_chosen: ask.only.is_some(),
    };
    Ok((job, req))
}

/// What a program hears that names a project by `given`, the id it was told
/// of one that `name` made as it proposed, where that one goes with another
/// project here by now, `mine`. Its user there can have renamed it since, and
/// a project is found by its name too, but the program means the one that it
/// proposed. A project here with that very id is that one, whatever either
/// computer calls it (`Sent::hear`). `done` is what didn't happen.
pub fn gone_to_another(
    given: &str,
    name: &str,
    made: &[(ProjectId, String)],
    mine: &Project,
    done: &str,
) -> Option<Reply> {
    let (id, proposed) = made.iter().find(|(id, _)| is_id(given, *id))?;
    let another = mine.id != *id && !link::same_name(&mine.name, proposed);
    another.then(|| {
        Reply::error(
            409,
            format!(
                "`{}` is the project that {name} added as you proposed `{proposed}`. It now \
                 goes with `{}` on this computer, so nothing was {done}. Name the project you \
                 mean: GET /v1/projects lists them.",
                given.trim(),
                mine.name
            ),
        )
    })
}

/// The one of `found`, or what to say of none or several: `said` gives
/// the two sentences.
fn one<'a, T>(found: &[&'a T], said: impl Fn() -> (String, String)) -> Result<&'a T, Reply> {
    match found {
        [one] => Ok(one),
        [] => Err(Reply::error(
            404,
            format!("{} GET /v1/projects lists the ones there are.", said().0),
        )),
        _ => Err(Reply::error(
            409,
            format!(
                "{} Give the project's id instead: GET /v1/projects lists them.",
                said().1
            ),
        )),
    }
}

/// Whether `given` is the id `id`, and not a name.
pub(super) fn is_id(given: &str, id: ProjectId) -> bool {
    uuid::Uuid::parse_str(given.trim()).is_ok_and(|g| g == id)
}

fn refused(why: String) -> Reply {
    Reply::error(403, why)
}

#[cfg(test)]
#[path = "transfer_pick_tests.rs"]
mod tests;
