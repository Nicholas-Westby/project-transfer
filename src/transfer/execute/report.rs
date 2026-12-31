//! What a transfer says of itself as it goes: a line in the log for each
//! change it could not make and one when it ends, kept apart so the
//! executor stays short.

use super::Run;
use crate::logging::one_line;
use crate::model::Direction;
use crate::net::Place;
use crate::transfer::{Failure, Summary};
use tracing::{debug, info, warn};

impl Run<'_> {
    /// A line that failed with no folder of this computer's going.
    pub(super) fn fail(&mut self, rel: &str, why: String, place: Place) {
        self.failed(rel, why, place, false);
    }

    /// A line that failed on this computer, `part_gone` when a folder was
    /// going by then.
    pub(super) fn fail_here(&mut self, rel: &str, why: String, part_gone: bool) {
        self.failed(rel, why, Place::Here, part_gone);
    }

    /// A line the other computer refused, `part_gone` when a folder there
    /// may have been going by then.
    pub(super) fn fail_there(&mut self, rel: &str, why: String, part_gone: bool) {
        self.failed(rel, why, Place::Peer, part_gone);
    }

    /// The summary that lists failures closes for good, so each one is
    /// logged here as well.
    fn failed(&mut self, rel: &str, why: String, place: Place, part_gone: bool) {
        let (here, peer) = (&self.here, self.conn.peer_name());
        let on = if place == Place::Peer { peer } else { here };
        // Escaped, so no file name can break the line.
        let line = one_line(&why);
        match self.direction {
            // Tried again until it goes, and its own output says it once.
            _ if self.pass.is_some() => debug!("a pass left {rel:?} of {here}, on {on}: {line}"),
            Direction::Push => {
                warn!("could not push {rel:?} from {here} to {peer}, on {on}: {line}")
            }
            Direction::Pull => {
                warn!("could not pull {rel:?} from {peer} to {here}, on {on}: {line}")
            }
        }
        let (folder, rel) = (self.folder.clone(), rel.to_string());
        let failure = Failure {
            folder,
            rel,
            why,
            place,
            part_gone,
        };
        self.summary.failures.push(failure);
    }
}

/// One line per transfer with what moved and how fast, to tell a slow
/// network from a slow disk later. One that was cancelled or failed says how
/// far it got, since a slow transfer is the one most likely to be cancelled.
/// The passes of a continuous push or pull can come every second.
pub(super) fn log_done(direction: Direction, peer: &str, s: &Summary, stopped: bool, pass: bool) {
    let line = summary_line(direction, peer, s, stopped);
    match pass {
        true => debug!("{line}"),
        false => info!("{line}"),
    }
}

fn summary_line(direction: Direction, peer: &str, s: &Summary, stopped: bool) -> String {
    let (verb, way) = match (direction, stopped) {
        (Direction::Push, false) => ("pushed", "to"),
        (Direction::Pull, false) => ("pulled", "from"),
        (Direction::Push, true) => ("stopped after pushing", "to"),
        (Direction::Pull, true) => ("stopped after pulling", "from"),
    };
    let secs = s.took_ms as f64 / 1000.0;
    let mb = s.bytes as f64 / 1e6;
    format!(
        "{verb} {} files ({mb:.1} MB) {way} {peer} in {secs:.1} s, {:.2} MB/s; \
         {} removed, {} unticked, {} not applied",
        s.files,
        mb / secs.max(0.001),
        s.removed,
        s.unticked,
        s.failures.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary() -> Summary {
        Summary {
            files: 3,
            folders: 1,
            bytes: 1_500_000,
            removed: 1,
            took_ms: 2_000,
            failures: vec![crate::transfer::Failure {
                folder: "app".into(),
                rel: "a.txt".into(),
                why: "The file is in use.".into(),
                place: crate::net::Place::Peer,
                part_gone: false,
            }],
            unticked: 2,
        }
    }

    #[test]
    fn a_finished_transfer_says_what_moved_and_how_fast() {
        assert_eq!(
            summary_line(Direction::Push, "Desk", &summary(), false),
            "pushed 3 files (1.5 MB) to Desk in 2.0 s, 0.75 MB/s; 1 removed, 2 unticked, 1 not \
             applied"
        );
    }

    #[test]
    fn a_transfer_that_stops_early_says_how_far_it_got() {
        assert_eq!(
            summary_line(Direction::Pull, "Desk", &summary(), true),
            "stopped after pulling 3 files (1.5 MB) from Desk in 2.0 s, 0.75 MB/s; \
             1 removed, 2 unticked, 1 not applied"
        );
        let push = summary_line(Direction::Push, "Desk", &summary(), true);
        assert!(
            push.starts_with("stopped after pushing 3 files (1.5 MB) to Desk"),
            "{push}"
        );
    }
}
