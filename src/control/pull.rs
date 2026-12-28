//! A pull or push a program asked for through the control API, by
//! running `Pull files` or as a transfer: the answer it gets for one that
//! nobody looked over first, and which is the whole transfer all the same
//! (`transfer::unattended`).

use super::http::Reply;
use super::job::Job;
pub use super::pull_places::{Here, Theirs, with_places};
pub use super::pull_plan::{Gone, Planned, Took};
use super::pull_said::Said;
use super::run::{ONCE_THERE, seconds};
use crate::transfer::Summary;
use crate::units::millis;
use serde_json::{Value, json};
use std::time::Duration;

/// The most paths an answer names in one list; a count stands for the rest.
pub const LISTED: usize = 200;

/// How a transfer for a program came to its end, once it could have
/// written.
#[derive(Clone, Debug, PartialEq)]
pub enum PullEnd {
    Done(Summary),
    /// Stopped on the way, and why. Some files may be copied already.
    Stopped(String),
    /// The program's time ran out, which stopped it.
    TimedOut,
}

/// The answer to a program whose time ran out while the two computers'
/// folders were still being compared, before anything was written.
pub fn not_compared_in_time(job: &Job, timeout: Duration) -> Reply {
    Reply::error(
        504,
        format!(
            "{} was still comparing `{}` on this computer with {} when your {} ran out, so \
             nothing was {}. Allow more time with \"timeout_seconds\".",
            job.named(),
            job.project_name,
            job.computer_name,
            seconds(timeout),
            job.done()
        ),
    )
}

/// The same where someone on the other computer had to approve it first,
/// and nobody had by then.
pub fn not_approved_in_time(job: &Job, timeout: Duration) -> Reply {
    Reply::error(
        504,
        format!(
            "{} was still waiting for someone on {} to approve it when your {} ran out, so \
             nothing was {}. {ONCE_THERE}",
            job.named(),
            job.computer_name,
            seconds(timeout),
            job.done()
        ),
    )
}

pub fn pull_result(
    job: &Job,
    plan: &Planned,
    end: &PullEnd,
    timeout: Duration,
    took: Duration,
) -> Value {
    // What only the computer written to had, by which of the two it is.
    let only = match job.pulls() {
        true => "only_here",
        false => "only_there",
    };
    let folders: Vec<Value> = plan
        .folders
        .iter()
        .map(|(name, path)| json!({ "name": name, "path": path }))
        .collect();
    let left_out: Vec<Value> = plan
        .left_out
        .iter()
        .map(|l| json!({ "folder": l.name, "reason": l.reason }))
        .collect();
    let ignored: Vec<&String> = plan.ignored.iter().take(LISTED).collect();
    let mut done = json!({
        "folders": folders,
        "left_out": left_out,
        "ignored": ignored,
        "ignored_files": plan.ignored_files,
        "skipped": plan.skipped.len(),
        "left_in_place": plan.left_in_place.len(),
    });
    if let Some(idle) = &plan.idle {
        done["unchanged"] = json!(idle);
    }
    let (said, exit_code, error) = match end {
        PullEnd::Done(s) => {
            let took = plan.took(s);
            done["files"] = json!(s.files);
            done["bytes"] = json!(s.bytes);
            done["removed"] = json!(took.removed.len());
            done["in_part"] = json!(took.in_part.len());
            done[only] = json!(took.only_here.len());
            done["failed"] = json!(s.failures.len());
            let failed = !s.failures.is_empty() || plan.pulls_no_folder();
            (Said::of(job, plan, s, &took), Some(i32::from(failed)), None)
        }
        PullEnd::Stopped(why) => (Said::stopped(job, plan), None, Some(stopped(job, why))),
        PullEnd::TimedOut => {
            let why = format!(
                "The {} was stopped when your {} ran out.",
                job.verb(),
                seconds(timeout)
            );
            (Said::stopped(job, plan), None, Some(stopped(job, &why)))
        }
    };
    let mut answer = match &job.command {
        Some(c) => json!({
            "command": c.label,
            "command_id": c.id,
            "builtin": c.builtin,
        }),
        None => json!({ "direction": job.verb() }),
    };
    let rest = json!({
        "computer": job.computer_name,
        "computer_id": job.computer,
        "project": job.project_name,
        "project_id": job.project,
        "exit_code": exit_code,
        "stdout": said.stdout,
        "stderr": said.stderr,
        "timed_out": *end == PullEnd::TimedOut,
        "truncated": said.cut || plan.ignored.len() > LISTED,
        "duration_ms": millis(took),
        job.done(): done,
    });
    for (key, value) in rest.as_object().into_iter().flatten() {
        answer[key] = value.clone();
    }
    if let Some(why) = error {
        answer["error"] = json!(why);
    }
    answer
}

/// What stopped a transfer, and that what it did by then is not undone.
fn stopped(job: &Job, why: &str) -> String {
    let end = if why.ends_with(['.', '!', '?']) {
        ""
    } else {
        "."
    };
    format!(
        "{why}{end} What it copied, replaced or removed by then stays that way, and each file \
         is whole. Ask again to {} the rest.",
        job.verb()
    )
}

#[cfg(test)]
#[path = "pull_part_tests.rs"]
mod part_tests;
#[cfg(test)]
#[path = "push_said_tests.rs"]
mod push_tests;
#[cfg(test)]
#[path = "pull_said_tests.rs"]
mod said_tests;
#[cfg(test)]
#[path = "pull_tests.rs"]
pub(super) mod tests;
#[cfg(test)]
#[path = "pull_took_tests.rs"]
mod took_tests;
