//! The answer a program gets for a pull, from how the wait for it ended:
//! the pull said how it went, or it is not going to.

use super::control_pull_words::{By, Went};
use crate::control::commands::Offered;
use crate::control::http::Reply;
use crate::control::pull::{Planned, PullEnd, not_compared_in_time, pull_result};
use crate::transfer::Cancelled;
use std::time::Duration;

/// How the request's wait for its pull ended.
pub(super) struct Waited {
    /// How the pull went, if it said.
    pub(super) went: Option<Went>,
    /// What it set out to do, which it tells as it begins to write.
    pub(super) plan: Option<Planned>,
    /// The program's time ran out, which told the pull to stop.
    pub(super) out_of_time: bool,
}

/// Why a pull that was writing ended without a word.
const UNEXPECTEDLY: &str = "The pull stopped unexpectedly on this computer; the log says more \
                            (Settings, Open log folder)";

pub(super) fn reply(cmd: &Offered, waited: Waited, timeout: Duration, took: Duration) -> Reply {
    match (waited.went, waited.plan) {
        (Some(Went::Ended(plan, end)), _) => {
            Reply::json(200, &pull_result(cmd, &plan, &end, timeout, took))
        }
        (Some(Went::Unstarted(e, _)), _) if e.downcast_ref::<Cancelled>().is_none() => {
            Reply::error(502, super::Stopped::of(&e, false).said(&cmd.computer_name))
        }
        (Some(Went::Unstarted(_, By::Time)), _) => not_compared_in_time(cmd, timeout),
        (Some(Went::Unstarted(..)), _) => Reply::error(
            409,
            "The pull was cancelled in the Project Transfer window on this computer before \
             anything was copied.",
        ),
        // It was writing and never said how it ended. Only what it had
        // set out to take tells what it may have taken, so the program
        // gets that, as for any pull that stopped.
        (None, Some(plan)) => {
            let end = match waited.out_of_time {
                // Told to stop, it hasn't said how it ended.
                true => PullEnd::TimedOut,
                false => PullEnd::Stopped(UNEXPECTEDLY.into()),
            };
            Reply::json(200, &pull_result(cmd, &plan, &end, timeout, took))
        }
        (None, None) if waited.out_of_time => not_compared_in_time(cmd, timeout),
        // It tells its plan before it writes, so it had written nothing.
        (None, None) => Reply::error(
            502,
            "The pull stopped unexpectedly on this computer before anything was copied. Ask \
             again; if it keeps happening, look at the log (Settings, Open log folder).",
        ),
    }
}

#[cfg(test)]
#[path = "control_pull_reply_tests.rs"]
mod tests;
