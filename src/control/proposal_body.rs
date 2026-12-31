//! A proposal as a program sends it to `POST /v1/proposals`. Which
//! computer, project and command it names are found by the core
//! (`core::control_proposals`), which asks that computer.

use super::http::Reply;
pub use super::proposal_item::{ItemBody, WhatBody};
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, PartialEq)]
pub struct ProposalBody {
    /// The paired computer, by name or id: left out where it is the only
    /// one.
    pub computer: Option<String>,
    pub items: Vec<ItemBody>,
}

/// Unknown fields are refused, so a misspelt one is said, not ignored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sent {
    #[serde(default)]
    computer: Option<String>,
    items: Vec<Value>,
}

/// Says what is wrong, and where the help shows it right.
pub fn bad(what: impl std::fmt::Display) -> Reply {
    Reply::error(
        400,
        format!("{what} GET /v1/help?topic=propose shows a proposal."),
    )
}

impl ProposalBody {
    pub fn read(body: &[u8]) -> Result<ProposalBody, Reply> {
        let value: Value = serde_json::from_slice(body)
            .ok()
            .filter(Value::is_object)
            .ok_or_else(|| bad("The body isn't JSON with the proposal in an object."))?;
        let sent: Sent = serde_json::from_value(value)
            .map_err(|e| bad(format!("The body isn't what a proposal takes: {e}.")))?;
        if let Some(why) = crate::proposals::count(sent.items.len()) {
            return Err(bad(why));
        }
        let mut items = Vec::new();
        for (at, item) in sent.items.into_iter().enumerate() {
            let item = ItemBody::read(item).map_err(|why| bad(format!("items[{at}]: {why}")))?;
            items.push(item);
        }
        let computer = sent.computer.filter(|c| !c.trim().is_empty());
        Ok(ProposalBody { computer, items })
    }
}

#[cfg(test)]
#[path = "proposal_body_tests.rs"]
mod tests;
