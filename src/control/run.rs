//! A run asked for through the control API: what the program sends, and
//! the answer it gets once the command has ended.

use super::brief::{LINES_LEFT_OUT, Length};
pub use super::collected::{Collected, OUTPUT_ROOM, Reached, STEP_ROOM};
use super::commands::{Offered, Want};
use super::http::Reply;
use crate::units;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::time::Duration;

/// Standalone /transfer and /compare have their own default.
pub const TRANSFER_SECONDS: u64 = 120;
pub const MOST_SECONDS: u64 = 3600;

#[derive(Debug)]
pub struct RunBody {
    pub want: Want,
    /// By name, as given; `commands::inputs_for` matches them to the
    /// command once it is known.
    pub inputs: Map<String, Value>,
    pub timeout: Duration,
    pub length: Length,
}

/// Unknown fields are refused, so a misspelt one is said, not ignored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sent {
    command: String,
    #[serde(default)]
    computer: Option<String>,
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    inputs: Map<String, Value>,
    #[serde(default)]
    timeout_seconds: Option<u64>,
    #[serde(default)]
    brief: bool,
    #[serde(default)]
    last_lines: Option<usize>,
}

impl RunBody {
    pub fn read(body: &[u8]) -> Result<RunBody, Reply> {
        Self::with_timeout(body, Default::default())
    }

    pub fn with_timeout(
        body: &[u8],
        default: crate::model::RemoteTimeout,
    ) -> Result<RunBody, Reply> {
        let bad =
            |what: String| Reply::error(400, format!("{what} GET /v1/help?topic=run shows a run."));
        let value: Value = serde_json::from_slice(body)
            .ok()
            .filter(Value::is_object)
            .ok_or_else(|| bad("The body isn't JSON with the run in an object.".into()))?;
        let sent: Sent = serde_json::from_value(value)
            .map_err(|e| bad(format!("The body isn't what a run takes: {e}.")))?;
        if sent.command.trim().is_empty() {
            return Err(bad("Say which command to run, by id or name.".into()));
        }
        let timeout = match sent.timeout_seconds {
            Some(seconds) => timeout_of(Some(seconds)).map_err(bad)?,
            None => default.duration(),
        };
        Ok(RunBody {
            want: Want {
                command: sent.command,
                computer: sent.computer,
                project: sent.project,
            },
            inputs: sent.inputs,
            timeout,
            length: Length {
                brief: sent.brief,
                last_lines: sent.last_lines,
            },
        })
    }
}

/// A program's `timeout_seconds`, or why it can't be one.
pub fn timeout_of(seconds: Option<u64>) -> Result<Duration, String> {
    let seconds = seconds.unwrap_or(TRANSFER_SECONDS);
    if !(1..=MOST_SECONDS).contains(&seconds) {
        return Err(format!(
            "\"timeout_seconds\" must be from 1 to {MOST_SECONDS}."
        ));
    }
    Ok(Duration::from_secs(seconds))
}

/// What helps a program whose time ran out before anyone approved what
/// it asked for.
pub const ONCE_THERE: &str =
    "Ask again once someone is there, or allow more time with \"timeout_seconds\".";

/// The answer to a check whose time ran out while the two copies were
/// being read.
pub fn still_comparing(cmd: &Offered, timeout: Duration) -> Reply {
    Reply::error(
        504,
        format!(
            "`{}` was still comparing the two copies of `{}` when your {} ran out, so it was \
             called off. Allow more time with \"timeout_seconds\".",
            cmd.command.label,
            cmd.command.project_name,
            seconds(timeout)
        ),
    )
}

/// The answer to a run whose time ran out before the command was known
/// to have started, which a program must not take for a run cut short.
/// Word that it started can be on its way just then, so only a run that
/// was never asked for is said not to have run.
pub fn never_started(cmd: &Offered, reached: Reached, timeout: Duration) -> Reply {
    let (label, name) = (&cmd.command.label, &cmd.computer_name);
    let time = seconds(timeout);
    let more = "allow more time with \"timeout_seconds\"";
    let why = match reached {
        Reached::Nothing => format!(
            "{name} hadn't answered when your {time} ran out, so `{label}` never ran. Check \
             that {name} is on with Project Transfer open, or {more}."
        ),
        Reached::Sending { done, total } if done < total => format!(
            "The files for `{label}` were still on their way to {name} when your {time} ran \
             out, {} of {}, so it never ran. {}.",
            units::size(done),
            units::size(total),
            capitalized(more)
        ),
        _ => {
            let waits = match cmd.command.gated {
                true => format!(
                    "Someone on {name} has to approve each run of it, and may not have by then. \
                     {ONCE_THERE}"
                ),
                false => format!(
                    "It may have been waiting its turn: a command waits while an earlier run of it \
                     is under way. Ask again, or {more}."
                ),
            };
            format!(
                "`{label}` hadn't started on {name}, as far as {name} had said, when your {time} \
                 ran out, so the run was called off. {waits}"
            )
        }
    };
    Reply::error(504, why)
}

/// The answer when the time ran out while paired computers were still
/// being asked which of them runs the command.
pub fn unfound_in_time(want: &Want, timeout: Duration) -> Reply {
    let (time, named) = (seconds(timeout), want.command.trim());
    let more = "allow more time with \"timeout_seconds\"";
    let why = match want.of_one_computer() {
        // It named one computer's command already, and all were asked
        // because that isn't one this computer knew.
        true => format!(
            "This computer hadn't heard of the command `{named}` names, so it asked every \
             paired computer what they run, and they hadn't all answered when your {time} \
             ran out. Nothing ran. Check the id or the names against GET /v1/commands?brief, or \
             {more}."
        ),
        false => format!(
            "The paired computers hadn't all said what they run when your {time} ran out, so \
             `{named}` never ran. Give the command's id or name its computer with \
             \"computer\", which asks that computer alone, or {more}."
        ),
    };
    Reply::error(504, why)
}

/// "1 second", "30 seconds".
pub fn seconds(time: Duration) -> String {
    match time.as_secs() {
        1 => "1 second".into(),
        n => format!("{n} seconds"),
    }
}

/// How a run came to its end, as far as this computer saw.
pub enum Ended {
    /// None when something stopped the command where it ran.
    Exited(Option<i32>),
    /// Its time ran out here, which hung up and so stopped it there.
    TimedOut,
    /// The run was lost once the command had started, and why. How the
    /// command ended there isn't known here.
    Lost(String),
}

/// `took` is how long the command ran: no time where it never started.
pub fn result(cmd: &Offered, out: &Collected, ended: &Ended, took: Duration) -> Value {
    let (exit_code, timed_out) = match ended {
        Ended::Exited(code) => (*code, false),
        Ended::TimedOut => (None, true),
        Ended::Lost(_) => (None, false),
    };
    let mut answer = json!({
        "command": cmd.command.label,
        "command_id": cmd.command.id,
        "computer": cmd.computer_name,
        "computer_id": cmd.computer,
        "project": cmd.command.project_name,
        "project_id": cmd.command.project,
        "exit_code": exit_code,
        "stdout": out.stdout,
        "stderr": out.stderr,
        "timed_out": timed_out,
        "truncated": out.is_cut(),
        "duration_ms": units::millis(took),
    });
    if cmd.command.chain.is_some() {
        answer["steps"] = json!(out.steps);
    }
    if let Some(sent) = &out.sent {
        answer["sent"] = sent.clone();
    }
    if out.left_out > 0 {
        answer[LINES_LEFT_OUT] = json!(out.left_out);
    }
    if let Ended::Lost(why) = ended {
        answer["error"] = json!(why);
    }
    answer
}

fn capitalized(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Why the other computer, `name`, didn't run what a program asked for. A
/// run that came too soon for the command's rate limit there is a 429 that
/// says how long to wait, as that computer told it; anything else a 502.
pub fn not_run(e: &anyhow::Error, name: &str) -> Reply {
    let why = crate::net::why_not(e, name);
    match e.downcast_ref::<crate::net::TooSoon>() {
        Some(soon) => {
            // A part of a second is a whole one to wait.
            let wait = soon.wait.as_secs().max(1);
            let said = json!({ "error": why, "retry_after_seconds": wait });
            Reply::json(429, &said).after(wait)
        }
        None => Reply::error(502, why),
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
