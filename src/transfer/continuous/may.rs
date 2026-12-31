//! Whether a continuous push or pull can go on: what the other computer
//! allows, and what the two need to have in common before a pass can tell
//! whose a change is. What can't is said in full, with what to do.

use super::super::look::Looked;
use super::super::theirs::Theirs;
use super::super::{LeftOut, prepare::unexpected};
use super::gone::Gone;
use super::{Order, Reached, There, on};
use crate::model::{Direction, FolderId};
use crate::net::{Connection, Shared};
use crate::protocol::Response;
use crate::remote_commands::{PULL_FILES_LABEL, PUSH_FILES_LABEL};

/// Why one can't start or go on, where trying again changes nothing: a
/// sentence with what to do.
#[derive(Debug, PartialEq, Eq)]
pub struct Cannot(pub String);

impl std::fmt::Display for Cannot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Cannot {}

/// How one was ended on the other computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverThere {
    /// By its user.
    Stopped,
    /// The app there closed.
    Closed,
}

impl std::fmt::Display for OverThere {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            OverThere::Stopped => "It was stopped on the other computer.",
            OverThere::Closed => "Project Transfer was closed on the other computer.",
        })
    }
}

impl std::error::Error for OverThere {}

fn cannot(why: impl Into<String>) -> anyhow::Error {
    Cannot(why.into()).into()
}

const GONE: &str = "The project is no longer on this computer.";
/// The two were never alike as far as anyone knows, or a folder is somewhere
/// else since.
const UNTOLD: &str = "nothing tells which computer changed what since they were alike.";

/// Fails where the other computer doesn't have the project, doesn't let this
/// one transfer it that way, or has its user approve each time.
pub(super) async fn allowed(
    peer: &str,
    shared: &Shared,
    order: &Order,
    status: &Theirs,
) -> anyhow::Result<()> {
    let name = {
        let projects = shared.projects.read().await;
        let mine = projects.iter().find(|p| p.id == order.project);
        mine.map(|p| p.name.clone()).ok_or_else(|| cannot(GONE))?
    };
    let push = order.direction == Direction::Push;
    if !status.projects.iter().any(|p| p.id == order.project) {
        return Err(cannot(match push {
            true => format!("{peer} doesn't have `{name}` yet. Push it there once first."),
            false => format!("{peer} doesn't have `{name}`. Choose a computer that does."),
        }));
    }
    let may = status.check(peer, order.direction, order.project);
    may.map_err(|e| cannot(format!("{e:#}")))?;
    if status.asks_each_time(order.project, order.direction) {
        let (does, way, grant) = match push {
            true => ("push", "pushing", PUSH_FILES_LABEL),
            false => ("pull", "pulling", PULL_FILES_LABEL),
        };
        return Err(cannot(format!(
            "Someone on {peer} has to approve each {does} of `{name}`, so it can't go on by \
             itself. On {peer}, allow {way} for this computer, or edit `{grant}` there and turn \
             off its approval."
        )));
    }
    match push || status.continuous {
        true => Ok(()),
        false => Err(cannot(format!(
            "Update Project Transfer on {peer} for this: its version can't tell when files change \
             there."
        ))),
    }
}

/// Tells the other computer that it is on, and hears where it stands.
pub(super) async fn announce(
    conn: &mut Connection,
    shared: &Shared,
    order: &Order,
    told: &impl Fn(Reached),
) -> anyhow::Result<There> {
    let ask = on(shared, order, 0, 0).await;
    told(Reached::Telling);
    let answer = conn.request(&ask).await?;
    let there = read(conn, answer)?;
    told(Reached::Known(there));
    Ok(there)
}

/// What an answer to `Request::Continuous` says.
pub fn read(conn: &Connection, answer: Response) -> anyhow::Result<There> {
    match answer {
        Response::Continuous { stopped: true, .. } => Err(OverThere::Stopped.into()),
        Response::Continuous { closing: true, .. } => Err(OverThere::Closed.into()),
        Response::Continuous { seen, slow, .. } => Ok(There { seen, slow }),
        Response::Refused { reason } => Err(cannot(reason)),
        other => Err(unexpected(conn, "the request to keep it going", other)),
    }
}

/// The folders a pass brings in line, and the ones it leaves out.
pub(super) struct Covered {
    pub(super) folders: Vec<FolderId>,
    /// What they are called.
    pub(super) names: Vec<String>,
    pub(super) left_out: Vec<LeftOut>,
    /// One of those can go any moment, as once the drive it is on is back.
    pub(super) away: bool,
    /// One isn't where this computer has it.
    pub(super) in_part: bool,
}

/// Fails where not even the first pass would bring any of the project's
/// folders in line.
pub(super) fn covered(order: &Order, peer: &str, looked: &Looked) -> anyhow::Result<Covered> {
    let push = order.direction == Direction::Push;
    let does = if push { "Push" } else { "Pull" };
    let local = looked.local.as_ref().ok_or_else(|| cannot(GONE))?;
    let record = looked.scans.pass.as_ref();
    let (from, to) = match push {
        true => ("this computer", peer),
        false => (peer, "this computer"),
    };
    let missing = |id| record.is_some_and(|r| r.away.contains(&id));
    let (mut folders, mut names, mut out) = (Vec::new(), Vec::new(), Vec::new());
    let mut away = false;
    for f in &local.folders {
        let there = looked.scans.remote.get(&f.id).filter(|s| s.set_up);
        let gone = record.and_then(|r| r.gone.get(&f.id));
        let reason = if f.local_path.is_none() {
            format!("It has no folder on this computer yet. {does} the project once first.")
        } else if there.is_none() {
            format!("It has no folder on {peer} yet. {does} the project once first.")
        } else if missing(f.id) {
            away = true;
            "It isn't where it was on this computer any more. Connect the drive it was on, or \
             choose on the project's page where it is now. Then it goes on by itself."
                .into()
        } else if there.is_some_and(|s| !s.exists) {
            away = true;
            format!(
                "It isn't where it was on {peer} any more. Connect the drive it was on, or choose \
                 on {peer} where it is now. Then it goes on by itself."
            )
        } else if record.is_none_or(|r| !r.knows(f.id)) {
            away |= order.began;
            format!("The two copies differ, and {UNTOLD} {does} the project once first.")
        } else if let Some(gone) = gone {
            away = true;
            let does = does.to_lowercase();
            match gone {
                Gone::All => format!(
                    "It has no files on {from} any more, so nothing was removed on {to}. If that \
                     is meant, {does} the project."
                ),
                Gone::Most => format!(
                    "More than half of its files are gone from {from}, so nothing was removed on \
                     {to}. If that is meant, {does} the project."
                ),
                Gone::There => format!(
                    "It has no files on {to} any more, so nothing goes there by itself. To bring \
                     them back, {does} the project."
                ),
            }
        } else {
            folders.push(f.id);
            names.push(f.name.clone());
            continue;
        };
        let name = f.name.clone();
        out.push(LeftOut { name, reason });
    }
    if looked.compared == 0 && !order.began {
        return Err(cannot(match out.as_slice() {
            [one] => one.reason.clone(),
            _ => format!(
                "The two copies of `{}` differ, and {UNTOLD} {does} it once first: from then on, \
                 what changes goes by itself.",
                local.name
            ),
        }));
    }
    Ok(Covered {
        folders,
        names,
        left_out: out,
        away,
        in_part: record.is_some_and(|r| !r.away.is_empty()),
    })
}

#[cfg(test)]
#[path = "may_tests.rs"]
mod tests;
