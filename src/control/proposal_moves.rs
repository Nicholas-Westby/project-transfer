//! The moves of a proposed groups item, looked at before it goes out: one
//! that the other computer would turn away can say here what to do first.

use super::commands::names;
use super::proposal_body::{ItemBody, WhatBody};
use super::proposal_find::There;
use crate::model::groups::Change;
use crate::plain::same;
use crate::proposals::Held;
use crate::protocol::ProjectSummary;
use crate::remote_commands::{PULL_FILES_LABEL, PUSH_FILES_LABEL};

/// Whether the other computer takes the moves in `edits`, as far as shows
/// from here. Where it takes any command it finds each itself. Elsewhere it
/// takes one that it offers or that an earlier item adds or names anew.
pub(super) fn moves(
    edits: &[Change],
    p: &ProjectSummary,
    there: &There,
    earlier: &[ItemBody],
) -> Result<(), String> {
    let has = |all: &[Held]| all.iter().any(|h| h.project == p.id);
    if there.both.is_some_and(has) {
        return Ok(());
    }
    let offered = |given: &str| {
        let mut here = there.offered.iter().filter(|c| c.project == p.id);
        here.any(|c| names(given, &c.label, c.id))
    };
    let added = |given: &str| {
        let here = earlier.iter().filter(|i| names(&i.project, &p.name, p.id));
        here.filter_map(given_name).any(|n| same(given, n))
    };
    let name = there.name;
    for edit in edits {
        let Change::Move { command, .. } = edit else {
            continue;
        };
        if offered(command) || added(command) {
            continue;
        }
        let only = format!("{name} doesn't run `{command}` for this computer");
        return Err(match there.both {
            None => format!(
                "{only}, and the version of Project Transfer there moves no other command. \
                 Update Project Transfer on {name}, then propose again."
            ),
            Some(_) => format!(
                "{only}. It moves its other commands only in projects both computers have, and \
                 this one doesn't have `{}`. Pull or push that project first.",
                p.name
            ),
        });
    }
    Ok(())
}

/// The name an item gives the command it adds or changes, if any.
fn given_name(item: &ItemBody) -> Option<&str> {
    match &item.what {
        WhatBody::New { name, .. } | WhatBody::NewChain { name, .. } => Some(name),
        WhatBody::Change { name, .. } => name.as_deref(),
        WhatBody::PullFiles => Some(PULL_FILES_LABEL),
        WhatBody::PushFiles => Some(PUSH_FILES_LABEL),
        WhatBody::Environment => Some(crate::remote_commands::ENVIRONMENT_LABEL),
        WhatBody::Project(_) | WhatBody::Delete(_) | WhatBody::Groups(_) | WhatBody::Ignores(_) => {
            None
        }
    }
}
