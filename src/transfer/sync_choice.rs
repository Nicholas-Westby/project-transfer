//! Which way a sync goes, from what `sync_count` counted, and why, in
//! words for the preview.

use super::sync_count::Tally;
use crate::model::Direction;
use std::cmp::Ordering;

/// Which way a sync went, and the counts that decided it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncChoice {
    pub direction: Direction,
    /// Boxed: every preview carries a choice, and a larger one would make
    /// each transfer state as large as a preview.
    pub tally: Box<Tally>,
}

impl SyncChoice {
    /// More newer changes wins. A tie goes to the side with the newest
    /// change, and anything still tied pushes.
    pub fn from_tally(tally: Tally) -> SyncChoice {
        let direction = match tally.here.cmp(&tally.there) {
            Ordering::Greater => Direction::Push,
            Ordering::Less => Direction::Pull,
            Ordering::Equal if tally.newest_there > tally.newest_here => Direction::Pull,
            Ordering::Equal => Direction::Push,
        };
        SyncChoice {
            direction,
            tally: Box::new(tally),
        }
    }

    /// One plain sentence for the preview: which way, and why.
    pub fn reason(&self, peer: &str) -> String {
        let t = &self.tally;
        let verb = match self.direction {
            Direction::Push => "push",
            Direction::Pull => "pull",
        };
        let why = match (t.here.cmp(&t.there), self.direction) {
            (Ordering::Greater, _) => {
                format!(
                    "{} newer changes here, {} on {peer}",
                    have(t.here),
                    none_or(t.there)
                )
            }
            (Ordering::Less, _) => {
                format!(
                    "{} newer changes on {peer}, {} here",
                    have(t.there),
                    none_or(t.here)
                )
            }
            (Ordering::Equal, _) if t.here == 0 => {
                "neither computer has files with newer changes".to_string()
            }
            (Ordering::Equal, Direction::Pull) => format!(
                "{} newer changes on each computer, and the newest change is on {peer}",
                have(t.here)
            ),
            (Ordering::Equal, Direction::Push) if t.newest_here > t.newest_there => format!(
                "{} newer changes on each computer, and the newest change is here",
                have(t.here)
            ),
            (Ordering::Equal, Direction::Push) => format!(
                "{} newer changes on each computer, and on a tie it pushes",
                have(t.here)
            ),
        };
        let mut said = format!("Sync chose to {verb}: {why}.");
        // A removal is inferred, not seen: the other side lacks a file both
        // held, so the user gets to check it.
        if t.removed_here + t.removed_there > 0 {
            said.push_str(&format!(
                " Removed since the last transfer: {} here, {} on {peer}.",
                none_or(t.removed_here),
                none_or(t.removed_there)
            ));
        }
        // As after an update, until the next transfer keeps one.
        if t.unrecorded > 0 {
            said.push_str(
                " There's no record yet of what both computers held after the last transfer, so \
                 files removed since then count as new. To pass removals on, push or pull \
                 instead.",
            );
        }
        said
    }

    /// Said when comparing a sync again sends it the other way.
    pub fn turned_around(&self) -> String {
        let (now, was) = match self.direction {
            Direction::Push => ("pushes", "pulling"),
            Direction::Pull => ("pulls", "pushing"),
        };
        format!(
            "Sync now {now} instead of {was}: the new ignore list changed which side has more \
             files with newer changes. Check the lists again before you confirm."
        )
    }
}

/// "1 file has", "7 files have".
fn have(n: u64) -> String {
    match n {
        1 => "1 file has".to_string(),
        n => format!("{n} files have"),
    }
}

fn none_or(n: u64) -> String {
    match n {
        0 => "none".to_string(),
        n => n.to_string(),
    }
}

#[cfg(test)]
#[path = "sync_choice_tests.rs"]
mod tests;
