//! How each proposal that waited in the window stopped waiting: decided
//! here, taken back, turned away or gone with its computer's pairing, and
//! whether a decision of this computer's user reached it too late. The
//! window learns it with the list of those that wait, so it can say why
//! one it showed went, and that nothing was saved of a decision that came
//! after it ended.

use super::{Book, ProposalId, Received, State};

/// How many the window hears of: more than can end between two of its
/// frames.
pub const KEPT: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// This computer's user decided the last of it that waited.
    Decided,
    /// The computer that made it took it back.
    Withdrawn,
    /// Turned away when proposals were turned off.
    TurnedAway,
    /// Gone with the pairing of the computer that made it.
    Unpaired,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    pub id: ProposalId,
    pub how: How,
    /// A decision of this computer's user reached it after it ended, so
    /// nothing of that decision was saved.
    pub too_late: bool,
}

/// How `r`, which waits no longer, ended: a withdrawal or turning
/// proposals off ends all that still waits at once, so an item ended so
/// says how the whole ended.
pub fn how(r: &Received) -> How {
    let any = |s: State| r.items.iter().any(|i| i.state == s);
    match (any(State::Withdrawn), any(State::TurnedAway)) {
        (true, _) => How::Withdrawn,
        (false, true) => How::TurnedAway,
        (false, false) => How::Decided,
    }
}

/// Notes in `ended` each of `before`, what waited, that `book` has
/// waiting no longer, or has no longer at all, as unpairing forgets it.
pub fn note(ended: &mut Vec<Ended>, before: &[Received], book: &Book) {
    for r in before {
        let now = book.received(r.from, r.id);
        if now.is_some_and(Received::waiting) {
            continue;
        }
        ended.retain(|e| e.id != r.id);
        ended.push(Ended {
            id: r.id,
            how: now.map_or(How::Unpaired, how),
            too_late: false,
        });
    }
    trim(ended);
}

/// Notes that a decision of this computer's user reached `id` after it
/// ended `how`.
pub fn too_late(ended: &mut Vec<Ended>, id: ProposalId, how: How) {
    match ended.iter_mut().find(|e| e.id == id) {
        Some(e) => e.too_late = true,
        None => ended.push(Ended {
            id,
            how,
            too_late: true,
        }),
    }
    trim(ended);
}

fn trim(ended: &mut Vec<Ended>) {
    let extra = ended.len().saturating_sub(KEPT);
    ended.drain(..extra);
}

#[cfg(test)]
#[path = "ended_tests.rs"]
mod tests;
