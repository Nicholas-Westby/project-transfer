//! A pull or push asked for through the control API, as the program sends
//! it. Which computer and project it names are found by the core
//! (`core::control_transfer`), which knows them.

use super::http::Reply;
use super::run::timeout_of;
use crate::model::Direction;
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub struct TransferBody {
    pub direction: Direction,
    /// The project, by name or id.
    pub project: String,
    /// The paired computer, by name or id: left out where it is the only
    /// one.
    pub computer: Option<String>,
    pub timeout: Duration,
}

/// Unknown fields are refused, so a misspelt one is said, not ignored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sent {
    direction: String,
    project: String,
    #[serde(default)]
    computer: Option<String>,
    #[serde(default)]
    timeout_seconds: Option<u64>,
}

impl TransferBody {
    pub fn read(body: &[u8]) -> Result<TransferBody, Reply> {
        let bad =
            |what: String| Reply::error(400, format!("{what} GET /v1/help shows a transfer."));
        let value: Value = serde_json::from_slice(body)
            .ok()
            .filter(Value::is_object)
            .ok_or_else(|| bad("The body isn't JSON with the transfer in an object.".into()))?;
        let sent: Sent = serde_json::from_value(value)
            .map_err(|e| bad(format!("The body isn't what a transfer takes: {e}.")))?;
        let direction = match sent.direction.trim() {
            "push" => Direction::Push,
            "pull" => Direction::Pull,
            _ => return Err(bad("\"direction\" must be \"push\" or \"pull\".".into())),
        };
        if sent.project.trim().is_empty() {
            return Err(bad("Say which project, by name or id.".into()));
        }
        let timeout = timeout_of(sent.timeout_seconds).map_err(bad)?;
        let computer = sent.computer.filter(|c| !c.trim().is_empty());
        Ok(TransferBody {
            direction,
            project: sent.project,
            computer,
            timeout,
        })
    }
}

#[cfg(test)]
#[path = "transfer_body_tests.rs"]
mod tests;
