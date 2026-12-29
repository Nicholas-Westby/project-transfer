//! Which file the viewer is asked to show, and where it was opened.

use crate::manifest::{Change, Entry, Kind};
use crate::model::{Direction, FolderId, InstanceId, Project, ProjectId};
use crate::transfer::Preview;
use crate::transfer::changed::Edit;
use crate::transfer::check::Side;
use crate::transfer::listed::Listed;
use std::path::PathBuf;

/// Which copies of a file a line is about, in a preview or on a project's
/// page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copies {
    /// Only this computer has it.
    Here,
    /// Only the other computer has it.
    There,
    /// Both have it, with different content.
    Both,
    /// Both have it with the same content; only the modified time differs.
    SameContent,
}

impl Copies {
    /// Which copies the preview change `c` is about, or None when it is not
    /// about one file on each side: a folder, a link, or an entry another
    /// kind of entry replaces.
    pub fn of(c: &Change, direction: Direction) -> Option<Copies> {
        let (source, dest) = match direction {
            Direction::Push => (Copies::Here, Copies::There),
            Direction::Pull => (Copies::There, Copies::Here),
        };
        let file = |e: &Entry| matches!(e.kind, Kind::File { .. });
        match c {
            Change::Add(e) if file(e) => Some(source),
            Change::Update { entry, .. } if file(entry) => Some(Copies::Both),
            Change::TimestampOnly(e) if file(e) => Some(Copies::SameContent),
            Change::RemoveFile(_) => Some(dest),
            _ => None,
        }
    }

    /// Which copies there are of a file once `by` made this `edit`, or both
    /// computers did.
    pub fn after(edit: Edit, by: Option<Side>) -> Copies {
        match (edit, by) {
            (Edit::Changed, _) | (_, None) => Copies::Both,
            (Edit::Added, Some(Side::Here)) | (Edit::Removed, Some(Side::There)) => Copies::Here,
            (Edit::Added, Some(Side::There)) | (Edit::Removed, Some(Side::Here)) => Copies::There,
        }
    }

    /// Whether this computer's copy is read.
    pub fn here(self) -> bool {
        self != Copies::There
    }

    /// Whether the other computer's copy is read. Same content needs only
    /// the one here.
    pub fn there(self) -> bool {
        matches!(self, Copies::There | Copies::Both)
    }
}

/// Where a file was opened, which says what there is to tell of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opener {
    /// In the preview of a transfer that goes this way.
    Preview(Direction),
    /// On a project's page, in the card of the files that this side changed
    /// since the last transfer, or without one of those that both did.
    Page(Option<Side>),
}

impl Opener {
    /// Which way the list it is in has it go. One that both changed goes
    /// neither.
    pub fn way(self) -> Option<Direction> {
        match self {
            Opener::Preview(way) => Some(way),
            Opener::Page(by) => by.map(|by| match by {
                Side::Here => Direction::Push,
                Side::There => Direction::Pull,
            }),
        }
    }
}

/// One file of a list, to show.
#[derive(Clone, Debug, PartialEq)]
pub struct FileAsk {
    pub peer: InstanceId,
    pub project: ProjectId,
    pub folder: FolderId,
    /// The folder on this computer, as the preview names it. Empty where only
    /// the other computer has one.
    pub local_root: PathBuf,
    /// The file's path inside the folder, '/' separated.
    pub rel: String,
    pub copies: Copies,
    pub opener: Opener,
}

impl FileAsk {
    /// The file at `rel` in folder `folder`, an index into `p.folders`.
    pub fn new(p: &Preview, folder: usize, rel: &str, copies: Copies) -> FileAsk {
        let f = &p.folders[folder];
        let here = match p.request.direction {
            Direction::Push => &f.source_path,
            Direction::Pull => &f.dest_path,
        };
        FileAsk {
            peer: p.request.peer,
            project: p.request.project,
            folder: f.folder,
            local_root: PathBuf::from(here),
            rel: rel.to_string(),
            copies,
            opener: Opener::Preview(p.request.direction),
        }
    }

    /// The file of a line on the page of `p`, in the card of what `by`
    /// changed or both did. None where a copy here is to show and its folder
    /// has no place here any more.
    pub fn listed(p: &Project, peer: InstanceId, l: &Listed, by: Option<Side>) -> Option<FileAsk> {
        let folder = p.folders.iter().find(|f| f.id == l.folder);
        let place = folder.and_then(|f| f.local_path.clone());
        let copies = Copies::after(l.edit, by);
        Some(FileAsk {
            peer,
            project: p.id,
            folder: l.folder,
            local_root: match copies.here() {
                true => place?,
                false => place.unwrap_or_default(),
            },
            rel: l.rel.clone(),
            copies,
            opener: Opener::Page(by),
        })
    }
}

#[cfg(test)]
#[path = "ask_tests.rs"]
mod tests;
