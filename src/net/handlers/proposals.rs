//! The answering side of proposed commands: the core decides each answer,
//! since what is proposed waits there for this computer's user. Nothing
//! here or there changes a command until they accept.

use super::{Ctx, refused};
use crate::model::InstanceId;
use crate::net::NetEvent;
use crate::proposals::{Held, ProposalId, ProposedItem};
use crate::protocol::{Request, Response};
use tokio::sync::oneshot;

const UNANSWERED: &str = "That computer can't take proposals right now. Restart Project \
                          Transfer on it, then try again.";

/// What a paired computer asks about proposals.
#[derive(Debug)]
pub enum Ask {
    /// The items, and the projects of theirs that the computer has too.
    Propose(Vec<ProposedItem>, Vec<Held>),
    State(ProposalId),
    Withdraw(ProposalId),
}

/// A paired computer's question, for the core to answer.
#[derive(Debug)]
pub struct Asked {
    pub peer: InstanceId,
    pub peer_name: String,
    pub ask: Ask,
    /// `Proposal` for a proposal, `ProposalState` for the others.
    pub reply: oneshot::Sender<Response>,
}

pub(super) async fn answer(ctx: &Ctx<'_>, req: Request) -> Response {
    let ask = match req {
        Request::Propose { items, held } => Ask::Propose(items, held),
        Request::ProposalState { id } => Ask::State(id),
        Request::WithdrawProposal { id } => Ask::Withdraw(id),
        other => return refused(format!("{} isn't about proposals.", other.kind())),
    };
    let (reply, answered) = oneshot::channel();
    let asked = Asked {
        peer: ctx.peer.id,
        peer_name: ctx.peer.name.clone(),
        ask,
        reply,
    };
    if ctx.shared.events.send(NetEvent::Proposal(asked)).is_err() {
        return refused(UNANSWERED);
    }
    answered.await.unwrap_or_else(|_| refused(UNANSWERED))
}
