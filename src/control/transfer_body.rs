//! A pull or push asked for through the control API, as the program sends
//! it. Which computer and project it names are found by the core
//! (`core::control_transfer`), which knows them.

use super::brief::Length;
use super::http::Reply;
use super::run::timeout_of;
use crate::model::{Direction, Os};
use crate::transfer::chosen::Paths;
use crate::transfer::validate_rel;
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
    /// The paths it asks for, or None for the whole transfer.
    pub only: Option<Paths>,
    pub length: Length,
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
    #[serde(default)]
    files: Option<Vec<String>>,
    #[serde(default)]
    folder: Option<String>,
    #[serde(default)]
    brief: bool,
}

impl TransferBody {
    pub fn read(body: &[u8]) -> Result<TransferBody, Reply> {
        let shown = "GET /v1/help?topic=transfer shows a transfer.";
        let bad = |what: String| Reply::error(400, format!("{what} {shown}"));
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
        let only = only(sent.files, sent.folder).map_err(bad)?;
        let computer = sent.computer.filter(|c| !c.trim().is_empty());
        Ok(TransferBody {
            direction,
            project: sent.project,
            computer,
            timeout,
            only,
            length: Length::brief(sent.brief),
        })
    }
}

/// The most paths one transfer can name.
const MOST: usize = 1000;

/// What `files` and `folder` ask for, or what is wrong with them.
fn only(files: Option<Vec<String>>, folder: Option<String>) -> Result<Option<Paths>, String> {
    let Some(files) = files else {
        return match folder {
            Some(_) => Err("\"folder\" goes with \"files\", which is missing.".into()),
            None => Ok(None),
        };
    };
    if files.is_empty() || files.len() > MOST {
        return Err(format!(
            "\"files\" takes 1 to {MOST} paths. Leave it out for the whole project."
        ));
    }
    let paths: Result<Vec<String>, String> = files.iter().map(|p| path(p)).collect();
    Ok(Some(Paths {
        folder,
        paths: paths?,
    }))
}

/// `given` as a transfer has it: from the project's folder, with slashes.
fn path(given: &str) -> Result<String, String> {
    let rel = match Os::current() {
        Os::Windows => given.replace('\\', "/"),
        Os::MacOs | Os::Linux => given.to_owned(),
    };
    let rel = rel.strip_prefix("./").unwrap_or(&rel).trim_end_matches('/');
    validate_rel(rel).map_err(|why| {
        format!(
            "\"files\" has `{given}`, which isn't a path in a folder of the project, such as \
             `src/main.rs`: {why}"
        )
    })?;
    Ok(rel.to_owned())
}

#[cfg(test)]
#[path = "transfer_body_tests.rs"]
mod tests;
