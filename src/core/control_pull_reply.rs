//! The answer a program gets for a pull or push, from how the wait for it
//! ended: the transfer said how it went, or it is not going to.

use super::control_pull_words::{By, Unapproved, Went};
use super::control_transfer::OFF;
use crate::control::ends::{End, with_ends};
use crate::control::http::Reply;
use crate::control::job::Job;
use crate::control::pull::{
    Planned, PullEnd, not_approved_in_time, not_compared_in_time, pull_result,
};
use crate::net::Busy;
use crate::transfer::Cancelled;
use crate::transfer::chosen::Unfit;
use std::time::Duration;

/// How the request's wait for its transfer ended.
pub(super) struct Waited {
    /// How the transfer went, if it said.
    pub(super) went: Option<Went>,
    /// What it set out to do, which it tells as it begins to write.
    pub(super) plan: Option<Planned>,
    /// The program's time ran out, which told the pull to stop.
    pub(super) out_of_time: bool,
}

/// `me` is this computer, which the answer names as one end.
pub(super) fn reply(
    job: &Job,
    me: &End,
    waited: Waited,
    timeout: Duration,
    took: Duration,
) -> Reply {
    let verb = job.verb();
    let there = End {
        id: job.computer,
        name: job.computer_name.clone(),
    };
    let ended = |plan: &Planned, end: &PullEnd| {
        let answer = pull_result(job, plan, end, timeout, took);
        Reply::json(200, &with_ends(answer, job.direction, me, &there))
    };
    match (waited.went, waited.plan) {
        (Some(Went::Ended(plan, end)), _) => ended(&plan, &end),
        (Some(Went::Unstarted(e, _)), _) if e.is::<Busy>() => Reply::error(409, format!("{e}")),
        (Some(Went::Unstarted(e, _)), _) if e.is::<Unfit>() => Reply::error(400, format!("{e}")),
        (Some(Went::Unstarted(e, _)), _) if e.downcast_ref::<Cancelled>().is_none() => {
            Reply::error(502, super::Stopped::of(&e, false).said(&job.computer_name))
        }
        (Some(Went::Unstarted(e, By::Time)), _) if e.is::<Unapproved>() => {
            not_approved_in_time(job, timeout)
        }
        (Some(Went::Unstarted(_, By::Time)), _) => not_compared_in_time(job, timeout),
        (Some(Went::Unstarted(_, By::Setting)), _) => Reply::error(
            403,
            format!("The {verb} was stopped before anything was copied. {OFF}"),
        ),
        (Some(Went::Unstarted(..)), _) => Reply::error(
            409,
            format!(
                "The {verb} was cancelled in the Project Transfer window on this computer \
                 before anything was copied."
            ),
        ),
        // It was writing and never said how it ended. Only what it had
        // set out to take tells what it may have taken, so the program
        // gets that, as for any transfer that stopped.
        (None, Some(plan)) => {
            let end = match waited.out_of_time {
                // Told to stop, it hasn't said how it ended.
                true => PullEnd::TimedOut,
                false => PullEnd::Stopped(format!(
                    "The {verb} stopped unexpectedly on this computer; the log says more \
                     (Settings, Open log folder)"
                )),
            };
            ended(&plan, &end)
        }
        (None, None) if waited.out_of_time => not_compared_in_time(job, timeout),
        // It tells its plan before it writes, so it had written nothing.
        (None, None) => Reply::error(
            502,
            format!(
                "The {verb} stopped unexpectedly on this computer before anything was copied. \
                 Ask again; if it keeps happening, look at the log (Settings, Open log folder)."
            ),
        ),
    }
}

#[cfg(test)]
#[path = "control_pull_reply_tests.rs"]
mod tests;
