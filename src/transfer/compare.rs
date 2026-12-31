//! A compare: what differs between this computer's copy of a project and
//! the other computer's, file by file, read on both and written on
//! neither. The control API answers `POST /v1/compare` with it.

use super::changed::Paths;
use super::check::{Known, Side, edited_later};
use super::look::{For, look};
use super::preview::TransferRequest;
use super::theirs::Stage;
use crate::model::{Direction, ProjectId};
use crate::net::{Connection, Shared};
use crate::protocol::ProjectSummary;

/// What a compare found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Compared {
    /// Whether this computer has the project.
    pub here: bool,
    /// Whether the other computer has it.
    pub there: bool,
    /// The files each computer changed since their last transfer.
    pub paths: Paths,
    /// Where the description was edited later, when the two differ.
    pub description: Option<Side>,
    /// Of the files one computer lacks, how many count as added on the
    /// other only because no record says whether they were removed.
    pub unrecorded: u64,
    /// Whether a record of what both held after their last transfer told
    /// which side changed what. Without one, the later copy counts as the
    /// changed one.
    pub recorded: bool,
}

/// Compares the two computers' copies of `project`: this computer's id for
/// it, or the other computer's when it isn't here. `theirs` is that
/// computer's list of projects. `told` hears whether someone there has to
/// approve it.
pub async fn compare(
    conn: &mut Connection,
    shared: &Shared,
    project: ProjectId,
    theirs: &[ProjectSummary],
    told: impl Fn(Stage),
) -> anyhow::Result<Compared> {
    let req = TransferRequest {
        peer: conn.peer_id(),
        project,
        // A look counts both ways; nothing reads this.
        direction: Direction::Push,
        send_everything: false,
        only_chosen: false,
    };
    // Where that copy can be read only by a file command that needs its
    // user's approval, they are asked first, as for a transfer.
    let status = super::theirs::status(conn).await?;
    let there = {
        let projects = shared.projects.read().await;
        let mine = projects.iter().find(|p| p.id == project);
        let there = mine.and_then(|p| super::link::counterpart(&projects, p, &status.projects));
        there.unwrap_or(project)
    };
    status.approve_look(conn, there, &told).await?;
    // As a check for changes does: it won't read a folder gone from here as
    // one emptied, and the other computer logs it as a check.
    let mut known = Known::default();
    let looked = look(
        conn,
        shared,
        &req,
        theirs,
        For {
            known: Some(&mut known),
            list: Some(Paths::default()),
            pass: None,
        },
    )
    .await?;
    let mine = looked.local.as_ref().map(|p| p.description.clone());
    let description = looked
        .info
        .as_ref()
        .and_then(|i| edited_later(&mine.unwrap_or_default(), &i.description));
    let mut paths = looked.paths.unwrap_or_default();
    paths.sort();
    Ok(Compared {
        here: looked.local.is_some(),
        there: looked.info.is_some(),
        paths,
        description,
        unrecorded: looked.tally.unrecorded,
        recorded: looked.compared > 0,
    })
}
