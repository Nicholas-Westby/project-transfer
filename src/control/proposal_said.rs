//! What the control API answers about a proposal, and what the window of
//! the computer that made it says when it is decided: the same words, so
//! that a program and a person read the same.

use super::http::Reply;
use super::pull_notes::capital;
use crate::proposals::{ASK_AGAIN_SECS, Kind, ProposalId, Sent, SentItem, State};
use serde_json::{Value, json};

/// A proposal as the API answers it. `unasked` says why the other computer
/// wasn't asked just now, for an answer from what this one last heard.
pub fn answer(s: &Sent, unasked: Option<&str>) -> Value {
    let items: Vec<Value> = s.items.iter().map(item).collect();
    let mut out = json!({
        "id": s.id,
        "computer": s.to_name,
        "computer_id": s.to,
        "state": s.word(),
        "items": items,
        "reply": s.reply,
        "proposed_at_ms": s.at_ms,
        "asked_now": unasked.is_none(),
        "stdout": stdout(s),
    });
    if let Some(why) = unasked {
        out["unreachable"] = json!(why);
        out["stdout"] = json!(format!(
            "{} couldn't be asked just now, so this is what it said last; `unreachable` says \
             why. {}",
            s.to_name,
            stdout(s)
        ));
    }
    if s.waiting() {
        out["ask_again_seconds"] = json!(ASK_AGAIN_SECS);
    }
    out
}

fn item(i: &SentItem) -> Value {
    let known = i.kind != Kind::CreateProject || i.state == State::Applied;
    let mut out = json!({
        "kind": i.kind.word(),
        "project": i.project_name,
        "project_id": (known && !i.project.is_nil()).then_some(i.project),
        "name": i.name,
        "command_id": i.command,
        "state": i.state.word(),
    });
    if i.state == State::Rejected && !i.rejection_reason.is_empty() {
        out["rejection_reason"] = json!(i.rejection_reason);
    }
    out
}

/// The items of a proposal by where they stand, each by its name.
struct Parts {
    accepted: Vec<String>,
    rejected: Vec<String>,
    withdrawn: Vec<String>,
    turned_away: Vec<String>,
    waiting: Vec<String>,
}

impl Parts {
    fn of(s: &Sent) -> Parts {
        let named = |state: fn(&State) -> bool| -> Vec<String> {
            let picked = s.items.iter().filter(|i| state(&i.state));
            // A deletion comes last and names one command, or the names
            // after it in the list would read as deleted too.
            let (deleted, kept): (Vec<_>, Vec<_>) = picked.partition(|i| i.kind == Kind::Delete);
            let name = |i: &SentItem| match i.kind {
                Kind::Groups => format!("command groups in {}", i.project_name),
                Kind::CreateProject => format!("the new project `{}`", i.name),
                Kind::EditProject => format!("the edit of project `{}`", i.project_name),
                Kind::Ignores => format!("ignore rules for {}", i.project_name),
                Kind::Delete => format!("the deletion of `{}`", i.name),
                _ => format!("`{}`", i.name),
            };
            kept.into_iter().chain(deleted).map(name).collect()
        };
        Parts {
            accepted: named(|st| matches!(st, State::Accepted { .. } | State::Applied)),
            rejected: named(|st| *st == State::Rejected),
            withdrawn: named(|st| *st == State::Withdrawn),
            turned_away: named(|st| *st == State::TurnedAway),
            waiting: named(|st| st.waiting()),
        }
    }
}

/// What a program reads first: where it stands and what to do next.
pub fn stdout(s: &Sent) -> String {
    if s.unpaired {
        return format!(
            "{} is no longer paired with this computer, so nothing of this proposal waits \
             there, and this computer stopped asking about it. Pair the two computers again \
             before proposing to it.",
            s.to_name
        );
    }
    if s.gone {
        return format!(
            "{} no longer knows this proposal: it forgets one a day after it is decided, and \
             all of them when it is set up again or unpaired. Nothing of it waits there.",
            s.to_name
        );
    }
    let user = format!("{}'s user", s.to_name);
    let p = Parts::of(s);
    let mut said = Vec::new();
    if let Some(did) = did(&p) {
        said.push(format!("{user} {did}."));
    }
    if !p.withdrawn.is_empty() {
        let n = p.withdrawn.len();
        let was = if n == 1 { "was" } else { "were" };
        said.push(format!(
            "{} {was} withdrawn before {user} decided.",
            capital(&list(&p.withdrawn))
        ));
    }
    if !p.turned_away.is_empty() {
        let n = p.turned_away.len();
        let was = if n == 1 { "was" } else { "were" };
        said.push(format!(
            "{} {was} turned away: {user} turned off \"Let paired computers propose \
             commands\" while it waited. Ask them to turn it on, then propose again.",
            capital(&list(&p.turned_away))
        ));
    }
    for (at, item) in s.items.iter().enumerate() {
        if item.state == State::Rejected && !item.rejection_reason.is_empty() {
            said.push(format!(
                "They rejected item {}: \"{}\"",
                at + 1,
                item.rejection_reason
            ));
        }
    }
    if !s.reply.is_empty() {
        said.push(format!("They replied: \"{}\"", s.reply));
    }
    if !p.waiting.is_empty() {
        said.push(match said.is_empty() {
            true => format!("{user} hasn't decided yet: {} waiting.", be(&p.waiting)),
            false => format!("{} still waiting for them.", capital(&be(&p.waiting))),
        });
        said.push(format!(
            "Ask again in a while; once every {ASK_AGAIN_SECS} seconds is plenty."
        ));
    }
    if s.items.iter().any(|i| {
        i.kind == crate::proposals::Kind::Delete && matches!(i.state, State::Accepted { .. })
    }) {
        said.push("Deleted commands no longer appear in GET /v1/commands?brief.".into());
    } else if s
        .items
        .iter()
        .any(|i| matches!(i.state, State::Accepted { .. }))
    {
        let one = "Check GET /v1/commands?command=<its name> for current access and revisions.";
        said.push(one.into());
    }
    said.join(" ")
}

/// What a program reads once the other computer has a proposal.
pub fn taken(s: &Sent) -> String {
    let (what, each) = match s.items.len() {
        1 => ("what was proposed".to_string(), "accepts or rejects it"),
        n => (format!("the {n} proposed items"), "accepts or rejects each"),
    };
    let all = |kind: Kind| s.items.iter().all(|i| i.kind == kind);
    if all(Kind::Groups) || all(Kind::Ignores) {
        let what = match all(Kind::Groups) {
            true => "groups",
            false => "ignore rules",
        };
        return format!(
            "{}'s user can review the proposed {what}. Nothing changes until they accept. Check \
             GET /v1/proposals/{} in {ASK_AGAIN_SECS} seconds.",
            s.to_name, s.id
        );
    }
    if s.items
        .iter()
        .any(|i| i.kind == crate::proposals::Kind::Delete)
    {
        return format!(
            "{}'s user now sees {what} and {each}. Nothing changes until they accept. Check GET /v1/proposals/{} in {ASK_AGAIN_SECS} seconds. Accepting a deletion removes the command for everyone.",
            s.to_name, s.id
        );
    }
    format!(
        "{}'s user now sees {what} and {each}. Nothing changes there until they do, which may \
         take a while. GET /v1/proposals/{} says what they decided. After that, GET \
         /v1/commands?brief lists what you can run.",
        s.to_name, s.id
    )
}

/// A 429: the other computer takes no proposal from this one now, and says
/// when it may, in the body and in `Retry-After`, and which of this
/// computer's proposals waits there.
pub fn later(reason: &str, retry_after_s: u64, waiting: Option<ProposalId>) -> Reply {
    let out = json!({
        "error": reason,
        "retry_after_seconds": retry_after_s,
        "waiting_proposal": waiting,
    });
    Reply::json(429, &out).after(retry_after_s)
}

/// For the window of the computer that made the proposal, when the other
/// computer's user decided some of it since it last heard.
pub fn decided(s: &Sent) -> String {
    let user = format!("{}'s user", s.to_name);
    let p = Parts::of(s);
    let turned = (!p.turned_away.is_empty()).then(|| {
        let were = if p.turned_away.len() == 1 {
            "was"
        } else {
            "were"
        };
        (list(&p.turned_away), were)
    });
    let mut said = match (did(&p), turned) {
        (Some(did), None) => format!("{user} {did}, which a program on this computer proposed."),
        (Some(did), Some((names, were))) => format!(
            "{user} {did}, which a program on this computer proposed. They turned off \
             proposals, so {names} {were} turned away."
        ),
        (None, Some((names, were))) => format!(
            "{user} turned off proposals, so {names}, which a program on this computer \
             proposed, {were} turned away."
        ),
        (None, None) => format!("{user} decided what a program on this computer proposed."),
    };
    if !s.reply.is_empty() {
        said.push_str(&format!(" They replied: \u{201c}{}\u{201d}", s.reply));
    }
    said
}

/// "accepted `Lint` and rejected `Test`", or None while nothing is either.
fn did(p: &Parts) -> Option<String> {
    let accepted = (!p.accepted.is_empty()).then(|| format!("accepted {}", list(&p.accepted)));
    let rejected = (!p.rejected.is_empty()).then(|| format!("rejected {}", list(&p.rejected)));
    match (accepted, rejected) {
        (Some(a), Some(r)) => Some(format!("{a} and {r}")),
        (a, r) => a.or(r),
    }
}

fn list(names: &[String]) -> String {
    crate::core::name_list(names)
}

/// "`Lint` is", "`Lint` and `Test` are".
fn be(names: &[String]) -> String {
    match names.len() {
        1 => format!("{} is", names[0]),
        _ => format!("{} are", list(names)),
    }
}

#[cfg(test)]
#[path = "proposal_said_tests.rs"]
mod tests;
