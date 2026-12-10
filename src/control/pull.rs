//! Pull files run through the control API: the answer a program gets for
//! a pull that nobody looked over first, and which is the whole pull all
//! the same (`transfer::unattended`).

use super::commands::Offered;
use super::http::Reply;
pub use super::pull_places::{Here, Theirs, with_places};
pub use super::pull_plan::{Gone, Planned, Took};
use super::pull_said::Said;
use super::run::seconds;
use crate::transfer::Summary;
use serde_json::{Value, json};
use std::time::Duration;

/// The most paths an answer names in one list; a count stands for the rest.
pub const LISTED: usize = 200;

/// How a pull for a program came to its end, once it could have written.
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
pub fn not_compared_in_time(cmd: &Offered, timeout: Duration) -> Reply {
    let (label, name) = (&cmd.command.label, &cmd.computer_name);
    Reply::error(
        504,
        format!(
            "`{label}` was still comparing `{}` on this computer with {name} when your {} ran \
             out, so nothing was pulled. Allow more time with \"timeout_seconds\".",
            cmd.command.project_name,
            seconds(timeout)
        ),
    )
}

pub fn pull_result(
    cmd: &Offered,
    plan: &Planned,
    end: &PullEnd,
    timeout: Duration,
    took: Duration,
) -> Value {
    let c = &cmd.command;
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
    let mut pulled = json!({
        "folders": folders,
        "left_out": left_out,
        "ignored": ignored,
        "ignored_files": plan.ignored_files,
        "skipped": plan.skipped.len(),
        "left_in_place": plan.left_in_place.len(),
    });
    let (said, exit_code, error) = match end {
        PullEnd::Done(s) => {
            let took = plan.took(s);
            pulled["files"] = json!(s.files);
            pulled["bytes"] = json!(s.bytes);
            pulled["removed"] = json!(took.removed.len());
            pulled["in_part"] = json!(took.in_part.len());
            pulled["only_here"] = json!(took.only_here.len());
            pulled["failed"] = json!(s.failures.len());
            let failed = !s.failures.is_empty() || plan.pulls_no_folder();
            (Said::of(cmd, plan, s, &took), Some(i32::from(failed)), None)
        }
        PullEnd::Stopped(why) => (Said::stopped(cmd, plan), None, Some(stopped(why))),
        PullEnd::TimedOut => {
            let why = format!(
                "The pull was stopped when your {} ran out.",
                seconds(timeout)
            );
            (Said::stopped(cmd, plan), None, Some(stopped(&why)))
        }
    };
    let mut answer = json!({
        "command": c.label,
        "command_id": c.id,
        "builtin": c.builtin,
        "computer": cmd.computer_name,
        "computer_id": cmd.computer,
        "project": c.project_name,
        "project_id": c.project,
        "exit_code": exit_code,
        "stdout": said.stdout,
        "stderr": said.stderr,
        "timed_out": *end == PullEnd::TimedOut,
        "truncated": said.cut || plan.ignored.len() > LISTED,
        "duration_ms": took.as_millis() as u64,
        "pulled": pulled,
    });
    if let Some(why) = error {
        answer["error"] = json!(why);
    }
    answer
}

/// What stopped a pull, and that what it did by then is not undone.
fn stopped(why: &str) -> String {
    let end = if why.ends_with(['.', '!', '?']) {
        ""
    } else {
        "."
    };
    format!(
        "{why}{end} What it copied, replaced or removed by then stays that way, and each file \
         is whole. Ask again to pull the rest."
    )
}

#[cfg(test)]
#[path = "pull_part_tests.rs"]
mod part_tests;
#[cfg(test)]
#[path = "pull_said_tests.rs"]
mod said_tests;
#[cfg(test)]
#[path = "pull_tests.rs"]
pub(super) mod tests;
#[cfg(test)]
#[path = "pull_took_tests.rs"]
mod took_tests;
