//! Decides what a peer may ask for, before any handler runs.

use super::TooSoon;
use super::fault::on_peer;
use crate::model::{Direction, Peer, Permissions};
use crate::protocol::Request;
use std::fmt;

pub const UNPAIRED: &str = "These computers aren't paired. Pair them, then try again.";
pub const IDENTITY_CHANGED: &str = "This computer's identity changed. Unpair it and pair again.";
/// The same news, for the computer that noticed it.
pub const IDENTITY_CHANGED_THERE: &str = "its identity changed since you paired. If Project \
     Transfer was reinstalled on it, unpair it and pair again.";

/// Why a request was turned away. "This computer" is the asker in `theirs`
/// and the refusing computer in `ours`, so each side reads it as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// Sent back to the computer that asked.
    pub theirs: String,
    /// Shown here, after "Turned away <name>: ". None where this
    /// computer's user knows of it already, as when they said no.
    pub ours: Option<String>,
}

impl Refusal {
    /// For reasons that read the same from either side.
    pub fn same(text: impl Into<String>) -> Refusal {
        let text = text.into();
        Refusal {
            theirs: text.clone(),
            ours: Some(text),
        }
    }

    /// For one this computer's user has been told of.
    pub fn told(theirs: impl Into<String>) -> Refusal {
        Refusal {
            theirs: theirs.into(),
            ours: None,
        }
    }

    pub fn identity_changed() -> Refusal {
        Refusal {
            theirs: IDENTITY_CHANGED.into(),
            ours: Some(IDENTITY_CHANGED_THERE.into()),
        }
    }
}

/// How a request that a computer's user has to approve ended without it.
/// Nothing is wrong on either computer then, so it is no error of theirs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotApproved {
    Denied,
    /// Nobody answered in time.
    Unanswered,
}

impl NotApproved {
    /// What the computer that asked is sent. Every version sends these
    /// words, and the other one goes by them: leave them as they are.
    fn sent(self) -> &'static str {
        match self {
            NotApproved::Denied => "The host declined this request.",
            NotApproved::Unanswered => {
                "The approval request expired. Ask again when someone is there."
            }
        }
    }

    /// Which of them a refusal is, if any.
    pub fn read(refusal: &str) -> Option<NotApproved> {
        let all = [NotApproved::Denied, NotApproved::Unanswered];
        all.into_iter().find(|n| n.sent() == refusal)
    }

    /// The same for the user who asked, by the other computer's name.
    pub fn said(self, peer: &str) -> String {
        match self {
            NotApproved::Denied => format!("Someone on {peer} denied the request."),
            NotApproved::Unanswered => format!(
                "Nobody on {peer} answered the request in time. Ask again when someone is there."
            ),
        }
    }
}

impl fmt::Display for NotApproved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.sent())
    }
}

impl std::error::Error for NotApproved {}

/// `reason`, why the other computer refused a request, as an error there.
/// That its user didn't approve it is one of its own kind, and so is a
/// run that came too soon for the command's rate limit.
pub fn refused(reason: String) -> anyhow::Error {
    match (NotApproved::read(&reason), TooSoon::read(&reason)) {
        (Some(not), _) => not.into(),
        (None, Some(soon)) => soon.into(),
        (None, None) => on_peer(reason),
    }
}

/// Why `peer` didn't do what was asked of it, for whoever asked.
pub fn why_not(e: &anyhow::Error, peer: &str) -> String {
    match e.downcast_ref::<NotApproved>() {
        Some(not) => not.said(peer),
        None => format!("{e:#}"),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Need {
    /// Hello, pairing and parking: allowed for anyone who completed the
    /// handshake.
    Nothing,
    Paired,
    PullOrPush,
    Pull,
    Push,
}

pub fn need(req: &Request) -> Need {
    use Request as R;
    match req {
        // A computer behind NAT parks before it pairs, so that the one it
        // runs on can list it and start pairing too.
        R::Hello { .. }
        | R::PairCommit { .. }
        | R::PairReveal { .. }
        | R::PairFinal { .. }
        | R::Park => Need::Nothing,
        // The relay itself checks that it is paired with the target too.
        // Which commands a computer may run is said per command
        // (`remote_commands`), not by what it may push or pull.
        R::CompareProject { .. }
        | R::TransferStatus { .. }
        | R::ApproveFiles { .. }
        | R::Status
        | R::Relay { .. }
        | R::RunRemote { .. }
        | R::Notify(_)
        | R::Scratchpad(_)
        | R::ScratchpadFiles { .. }
        | R::RunEvents { .. }
        // Says of the asker's own one that it is over.
        | R::EndContinuous { .. } => Need::Paired,
        // Held as long as the asker may do it; the handler looks again.
        R::Continuous { direction, .. } => match direction {
            Direction::Push => Need::Push,
            Direction::Pull => Need::Pull,
        },
        // The handler tells it only of projects that computer has too.
        R::CommandGroups { .. } => Need::Paired,
        // Whoever proposes a command, nothing changes until this
        // computer's user accepts it (`proposals`).
        R::Propose { .. } | R::ProposalState { .. } | R::WithdrawProposal { .. } => Need::Paired,
        // A push preview reads the receiver's project and manifest, and
        // commands are exchanged on both push and pull.
        // Hashes too: a push preview hashes the receiver's copies, and
        // counts the files a folder it removes there takes along.
        R::ProjectInfo { .. }
        | R::Manifest { .. }
        | R::Hashes { .. }
        | R::CountFiles { .. }
        | R::ExchangeCommands { .. } => Need::PullOrPush,
        // Reading a file to show it hands over its content, as a pull does.
        R::GetFile { .. } | R::ReadFile { .. } | R::ReadStill { .. } | R::EndPull { .. } => {
            Need::Pull
        }
        R::BeginPush { .. }
        | R::PutFile { .. }
        | R::MakeDir { .. }
        | R::SetMtime { .. }
        | R::MakeSymlink { .. }
        | R::Remove { .. }
        | R::EndPush
        // Both decide where pushed files land.
        | R::SyncProject { .. }
        | R::SetFolderPath { .. } => Need::Push,
    }
}

/// `peer` is the stored peer matching both the Hello id and the keys.
/// `me` is this instance's name, for the refusal text the peer will show.
pub fn check(req: &Request, peer: Option<&Peer>, me: &str) -> Result<(), Refusal> {
    let n = need(req);
    if n == Need::Nothing {
        return Ok(());
    }
    let Some(peer) = peer else {
        return Err(Refusal {
            theirs: UNPAIRED.into(),
            ours: Some("it isn't paired with this computer.".into()),
        });
    };
    if permits(&n, peer.allows) {
        return Ok(());
    }
    let (theirs, tried) = match n {
        Need::Pull => (
            format!(
                "{me} doesn't let this computer pull from it. Allow pulling for it on {me}, then try again."
            ),
            "it tried to pull from this computer, which you haven't allowed.",
        ),
        Need::Push => (
            format!(
                "{me} doesn't let this computer push to it. Allow pushing for it on {me}, then try again."
            ),
            "it tried to push to this computer, which you haven't allowed.",
        ),
        _ => (
            format!(
                "{me} doesn't let this computer push to it or pull from it. Change its permissions on {me}, then try again."
            ),
            "it asked about a project, but you haven't allowed it to push to or pull from this \
             computer.",
        ),
    };
    Err(Refusal {
        theirs,
        ours: Some(format!(
            "{tried} Allow it under Manage paired computers if you meant to."
        )),
    })
}

/// Whether a paired computer that grants `granted` answers `req`. The asking
/// side checks this first: every refusal shows as a warning on the other
/// computer, so asking for what it won't share fills its activity.
pub fn may_ask(req: &Request, granted: Permissions) -> bool {
    permits(&need(req), granted)
}

fn permits(n: &Need, a: Permissions) -> bool {
    match n {
        Need::Nothing | Need::Paired => true,
        Need::PullOrPush => a.may_pull_from_me || a.may_push_to_me,
        Need::Pull => a.may_pull_from_me,
        Need::Push => a.may_push_to_me,
    }
}

#[cfg(test)]
#[path = "gate_tests.rs"]
mod tests;
