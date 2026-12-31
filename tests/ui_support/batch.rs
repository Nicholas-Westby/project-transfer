//! Batches of the seeded projects with Desktop Swift Heron, for the UI
//! tests and screenshots.

use super::seed::sample_preview;
use project_transfer::core::{Batch, BatchItem, BatchStep, ItemState, UiState};
use project_transfer::manifest::{Change, Entry, Kind, Plan};
use project_transfer::model::{Direction, TransferKind};
use project_transfer::net::Place;
use project_transfer::transfer::sync_count::{SyncChoice, Tally};
use project_transfer::transfer::{Failure, FolderPreview, Preview, Summary, TransferRequest};
use std::sync::Arc;

pub fn id(n: u128) -> uuid::Uuid {
    uuid::Uuid::from_u128(n)
}

fn folder(n: u128, name: &str, from: &str, to: &str, changes: Vec<Change>) -> FolderPreview {
    FolderPreview {
        folder: id(n),
        name: name.into(),
        source_path: from.into(),
        dest_path: to.into(),
        dest_will_be_created: false,
        plan: Plan {
            changes,
            needs_hash: vec![],
        },
        skipped: vec![],
        left_in_place: vec![],
        replaced: vec![],
        leftovers: vec![],
        baseline: Default::default(),
        ..Default::default()
    }
}

fn preview(s: &UiState, project: u128, direction: Direction, f: FolderPreview) -> Preview {
    Preview {
        request: TransferRequest {
            peer: s.selected_peer.unwrap(),
            project: id(project),
            direction,
            send_everything: false,
            only_chosen: false,
        },
        folders: vec![f],
        left_out: vec![],
        warnings: vec![],
        link: None,
        description: false,
        description_left: false,
        sync: None,
        files_only: false,
        unseen: false,
        in_place: false,
    }
}

/// tide-tables, the same on both computers.
pub fn matching(s: &UiState) -> Preview {
    let f = folder(
        23,
        "tide-tables",
        "/Users/jdoe/Dev/tide-tables",
        "D:\\dev\\tide-tables",
        vec![],
    );
    preview(s, 11, Direction::Push, f)
}

/// seed-catalog, only on the other computer, pulled into a new folder.
pub fn new_here(s: &UiState) -> Preview {
    let file = |rel: &str| {
        Change::Add(Entry {
            rel: rel.into(),
            kind: Kind::File {
                size: 4_000,
                mtime_ms: 0,
                exec: false,
            },
        })
    };
    let mut f = folder(
        24,
        "seed-catalog",
        "D:\\dev\\seed-catalog",
        "/Users/jdoe/Dev/seed-catalog",
        vec![file("README.md"), file("seeds.csv"), file("src/main.rs")],
    );
    f.dest_will_be_created = true;
    preview(s, 12, Direction::Pull, f)
}

pub fn item(project: u128, name: &str, preview: Option<Preview>, state: ItemState) -> BatchItem {
    BatchItem {
        project: id(project),
        name: name.into(),
        preview: preview.map(Arc::new),
        state,
    }
}

/// garden-planner with every kind of change, and tide-tables already the
/// same, both pushed.
pub fn push_batch(s: &UiState) -> Batch {
    Batch {
        peer: s.selected_peer.unwrap(),
        kind: TransferKind::Push,
        items: vec![
            item(
                10,
                "garden-planner",
                Some(sample_preview(s)),
                ItemState::Ready,
            ),
            item(11, "tide-tables", Some(matching(s)), ItemState::Ready),
        ],
        step: BatchStep::Ready,
    }
}

/// Every project synced: garden-planner pushes, seed-catalog pulls into a
/// new folder, and tide-tables is left out.
pub fn sync_batch(s: &UiState) -> Batch {
    let mut push = sample_preview(s);
    push.sync = Some(SyncChoice::from_tally(Tally {
        here: 4,
        ..Default::default()
    }));
    let mut pull = new_here(s);
    pull.sync = Some(SyncChoice::from_tally(Tally {
        there: 3,
        ..Default::default()
    }));
    let why = "Could not read /Users/jdoe/Dev/tide-tables: Permission denied (os error 13)";
    Batch {
        peer: s.selected_peer.unwrap(),
        kind: TransferKind::Sync,
        items: vec![
            item(10, "garden-planner", Some(push), ItemState::Ready),
            item(11, "tide-tables", None, ItemState::LeftOut(why.into())),
            item(12, "seed-catalog", Some(pull), ItemState::Ready),
        ],
        step: BatchStep::Ready,
    }
}

/// `push_batch` with seed-catalog pulled in too, after it ran: one done
/// with a file it couldn't write, one the same already, one that stopped
/// and one that never started.
pub fn finished_batch(s: &UiState) -> Batch {
    let mut b = sync_batch(s);
    b.items[0].state = ItemState::Done(Summary {
        files: 42,
        folders: 0,
        bytes: 9_800_000,
        removed: 2,
        took_ms: 3_100,
        failures: vec![Failure {
            folder: "app".into(),
            rel: "app/locked.db".into(),
            why: "The file is in use.".into(),
            place: Place::Peer,
            part_gone: false,
        }],
        unticked: 0,
    });
    b.items[1] = item(11, "tide-tables", Some(matching(s)), ItemState::Ready);
    b.items[2].state = ItemState::Failed(
        "Desktop Swift Heron closed the connection. This happened in the connection to Desktop \
         Swift Heron."
            .into(),
    );
    let mut later = new_here(s);
    later.request.project = id(13);
    b.items
        .push(item(13, "weather-log", Some(later), ItemState::NotStarted));
    b.step = BatchStep::Finished {
        took: std::time::Duration::from_secs(14),
    };
    b
}
