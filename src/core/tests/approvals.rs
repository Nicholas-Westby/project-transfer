//! What this computer's user hears of a request for approval that came to
//! nothing: their own no isn't news, let alone a warning, and that a
//! request came and went while nobody was here is.

use super::*;
use crate::command_text::CommandText;
use crate::core::Approval;
use crate::net::{NotApproved, Refusal};

const LAPTOP: InstanceId = InstanceId::from_u128(1);

/// A request by Laptop to run this computer's `Water`.
fn asked(f: &Fixture) -> Approval {
    let p = f.create("Garden", "garden");
    f.act(Action::AddCommand(
        p.id,
        CommandText::new("Water", "echo water"),
    ));
    let p = f.project();
    Approval::new(LAPTOP, "Laptop", &p, &p.commands[0])
}

#[test]
fn a_no_is_told_as_what_the_user_did() {
    let f = Fixture::new();
    let ask = asked(&f);
    let (core, id) = (f.core.core.clone(), ask.id);
    let runtime = f.core.runtime.as_ref().unwrap();
    let waits = runtime.spawn(async move { core.approve(ask.into()).await });
    wait_until(&f.core, "the request", |s| !s.approvals.is_empty());
    f.act(Action::AnswerRun(id, false));
    let refused = runtime.block_on(waits).unwrap().unwrap_err();
    assert_eq!(refused, Refusal::told("The host declined this request."));
    let read = NotApproved::read(&refused.theirs);
    assert_eq!(read, Some(NotApproved::Denied));
    let said = f.last_activity();
    assert_eq!(said.kind, ActivityKind::Info);
    assert_eq!(said.text, "Denied Laptop's request to run `Water`.");
}

#[test]
fn a_request_nobody_answers_is_told_here_too() {
    let f = Fixture::new();
    let ask = asked(&f);
    // Its time runs out at once there.
    let hurried = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap();
    let refused = hurried.block_on(f.core.core.approve(ask.into()));
    let why = "The approval request expired. Ask again when someone is there.";
    assert_eq!(refused.unwrap_err(), Refusal::told(why));
    assert_eq!(NotApproved::read(why), Some(NotApproved::Unanswered));
    let said = f.last_activity();
    assert_eq!(said.kind, ActivityKind::Warn);
    assert_eq!(
        said.text,
        "Turned away Laptop: it asked to run `Water`, and nobody here answered in time."
    );
}
