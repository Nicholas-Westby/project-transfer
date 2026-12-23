//! Why a transfer, or the comparison before it, stopped, and where it went
//! wrong: on this computer, on the other one or in the connection.

use crate::net::{NotApproved, Place};
use crate::transfer::Cancelled;

/// Why a transfer, or the comparison before it, stopped.
#[derive(Clone, Debug, PartialEq)]
pub struct Stopped {
    /// What went wrong, in the error's words.
    pub why: String,
    /// Where it went wrong; None once cancelled or not approved, which
    /// went wrong nowhere.
    pub place: Option<Place>,
    /// Whether it stopped while writing, so some files may be copied
    /// already; false while comparing, before anything is written.
    pub writing: bool,
    /// Set where the other computer's user didn't approve it.
    pub unapproved: Option<NotApproved>,
}

impl Stopped {
    pub fn of(e: &anyhow::Error, writing: bool) -> Stopped {
        let unapproved = e.downcast_ref::<NotApproved>().copied();
        let nowhere = unapproved.is_some() || e.is::<Cancelled>();
        Stopped {
            why: format!("{e:#}"),
            place: (!nowhere).then(|| Place::of(e)),
            writing,
            unapproved,
        }
    }

    /// What went wrong and where, as one text for the activity strip and
    /// a batch's projects.
    pub fn said(&self, peer: &str) -> String {
        match (self.unapproved, self.place) {
            (Some(not), _) => not.said(peer),
            (None, Some(place)) => placed(&self.why, place, peer),
            (None, None) => self.why.clone(),
        }
    }
}

/// "This happened on Desk.", said after an error.
pub fn happened(place: Place, peer: &str) -> String {
    match place {
        Place::Here => "This happened on this computer.".into(),
        Place::Peer => format!("This happened on {peer}."),
        Place::Connection => format!("This happened in the connection to {peer}."),
    }
}

/// `why`, then where it happened.
pub fn placed(why: &str, place: Place, peer: &str) -> String {
    let end = if why.ends_with(['.', '!', '?']) {
        ""
    } else {
        "."
    };
    format!("{why}{end} {}", happened(place, peer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::on_peer;

    #[test]
    fn an_error_says_which_computer_it_happened_on() {
        let denied = "Could not read /home/sam/dev/app: Permission denied (os error 13)";
        let there = Stopped::of(&on_peer(denied), false);
        assert_eq!(there.place, Some(Place::Peer));
        assert_eq!(
            there.said("Desk"),
            format!("{denied}. This happened on Desk.")
        );
        let here = Stopped::of(&anyhow::anyhow!("The disk is full."), true);
        assert_eq!(
            here.said("Desk"),
            "The disk is full. This happened on this computer."
        );
    }

    #[test]
    fn a_request_that_was_not_approved_went_wrong_nowhere() {
        let denied = Stopped::of(&NotApproved::Denied.into(), false);
        assert_eq!(denied.place, None);
        assert_eq!(denied.said("Desk"), "Someone on Desk denied the request.");
        let unanswered = Stopped::of(&NotApproved::Unanswered.into(), false);
        assert_eq!(unanswered.place, None);
        assert_eq!(
            unanswered.said("Desk"),
            "Nobody on Desk answered the request in time. Ask again when someone is there."
        );
    }

    #[test]
    fn a_cancel_happened_nowhere() {
        let c = Stopped::of(&Cancelled.into(), true);
        assert_eq!(c.place, None);
        assert_eq!(c.said("Desk"), Cancelled.to_string());
    }
}
