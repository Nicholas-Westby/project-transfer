//! A compare asked for through the control API (`POST /v1/compare`), as
//! the program sends it. Which computer and project it names are found by
//! the core (`core::control_compare`), which knows them.

use super::brief::Length;
use super::http::Reply;
use super::run::timeout_of;
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub struct CompareBody {
    /// The project, by name or id, on either computer.
    pub project: String,
    /// The paired computer, by name or id: left out where it is the only
    /// one.
    pub computer: Option<String>,
    pub timeout: Duration,
    pub length: Length,
}

/// Unknown fields are refused, so a misspelt one is said, not ignored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sent {
    project: String,
    #[serde(default)]
    computer: Option<String>,
    #[serde(default)]
    timeout_seconds: Option<u64>,
    #[serde(default)]
    brief: bool,
}

impl CompareBody {
    pub fn read(body: &[u8]) -> Result<CompareBody, Reply> {
        let shown = "GET /v1/help?topic=transfer shows a compare.";
        let bad = |what: String| Reply::error(400, format!("{what} {shown}"));
        let value: Value = serde_json::from_slice(body)
            .ok()
            .filter(Value::is_object)
            .ok_or_else(|| bad("The body isn't JSON with the compare in an object.".into()))?;
        let sent: Sent = serde_json::from_value(value)
            .map_err(|e| bad(format!("The body isn't what a compare takes: {e}.")))?;
        if sent.project.trim().is_empty() {
            return Err(bad("Say which project, by name or id.".into()));
        }
        let timeout = timeout_of(sent.timeout_seconds).map_err(bad)?;
        let computer = sent.computer.filter(|c| !c.trim().is_empty());
        Ok(CompareBody {
            project: sent.project,
            computer,
            timeout,
            length: Length::brief(sent.brief),
        })
    }
}

#[cfg(test)]
#[path = "compare_body_tests.rs"]
mod tests;
