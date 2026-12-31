//! A paired computer proposes commands to this one, asks how its proposal
//! went, or takes it back. What it proposes is held to the rules here
//! (`proposals::take_in`) and to the limits (`proposals::room`) before it
//! shows, and then waits for this computer's user. Nothing a turned-away
//! proposal holds reaches the window: only the log says it came, once a
//! minute at most for each computer.

use super::alerts::Alert;
use super::{Core, name_list};
use crate::model::{InstanceId, TakeProposals};
use crate::net::{Ask, Asked, UNPAIRED};
use crate::proposals::{
    Answer, Between, Heard, Held, Here, ItemProblem, Kind, Later, ProposalId, ProposedItem,
    Received, State, both_have, count, item_name, kinds_said, off, room, take_in,
};
use crate::protocol::Response;
use crate::transfer::projects::now_ms;
use std::sync::PoisonError;
use tracing::info;

impl Core {
    pub(super) fn proposal_asked(&self, asked: Asked) {
        let core = self.clone();
        tokio::spawn(async move {
            let Asked {
                peer,
                peer_name,
                ask,
                reply,
            } = asked;
            let answer = match ask {
                Ask::Propose(items, held) => {
                    Response::Proposal(core.take_proposal(peer, peer_name, items, &held).await)
                }
                Ask::State(id) => Response::ProposalState(core.heard_of(peer, id).await),
                Ask::Withdraw(id) => Response::ProposalState(core.withdrawn(peer, id).await),
            };
            let _ = reply.send(answer);
        });
    }

    pub(super) async fn take_proposal(
        &self,
        from: InstanceId,
        from_name: String,
        items: Vec<ProposedItem>,
        held: &[Held],
    ) -> Answer {
        if let Some(why) = count(items.len()) {
            self.log_turned_away(from, &from_name, "too many items");
            return Answer::Bad {
                reason: why,
                problems: Vec::new(),
            };
        }
        // Turning proposals off turns away what waits under this lock, and
        // unpairing forgets what a computer proposed under it after it
        // took the computer from the peers, which this holds still: a
        // proposal checked here can't slip in behind either.
        let mut book = self.proposals.book.lock().await;
        let peers = self.shared.peers.read().await;
        let settings = self.shared.settings.read().await.clone();
        let me = settings.name.clone();
        let Some(peer) = peers.iter().find(|p| p.id == from) else {
            self.log_turned_away(from, &from_name, "it is no longer paired");
            return Answer::Off {
                reason: UNPAIRED.into(),
            };
        };
        if settings.proposals == TakeProposals::Off {
            self.log_turned_away(from, &from_name, "proposals are off");
            return Answer::Off {
                reason: off(&me, "propose again"),
            };
        }
        let now = now_ms();
        if let Err(later) = room(&book.received, from, now) {
            self.log_turned_away(from, &from_name, "over a limit");
            let waiting = match later {
                Later::Waiting { id, .. } => Some(id),
                Later::Hourly { .. } => None,
            };
            return Answer::Later {
                reason: later.reason(&me),
                retry_after_s: later.retry_after_s(),
                waiting,
            };
        }
        let taken = {
            let projects = self.shared.projects.read().await;
            let between = Between {
                asker: &peer.fingerprint,
                asked: &self.shared.identity.fingerprint(),
            };
            let here = Here {
                orders: &settings.command_order,
                projects: &projects,
                custom: &settings.input_types,
                from,
                who: &from_name,
                me: &me,
                both: &both_have(&projects, held, between),
            };
            take_in(&items, &here)
        };
        let kept = match taken {
            Ok(kept) => kept,
            Err(problems) => {
                let why = format!("{} of its items can't be shown", problems.len());
                self.log_turned_away(from, &from_name, &why);
                return Answer::Bad {
                    reason: turned_away(&problems, items.len(), &me),
                    problems,
                };
            }
        };
        let r = Received {
            id: ProposalId::new_v4(),
            from,
            from_name: from_name.clone(),
            at_ms: now,
            items: kept,
            reply: String::new(),
            done_at_ms: None,
        };
        let id = r.id;
        let kinds: Vec<Kind> = r.items.iter().map(|i| i.kind()).collect();
        book.received.push(r);
        if let Err(e) = self.keep(&book) {
            book.received.pop();
            tracing::warn!("{e:#}");
            return Answer::Later {
                reason: format!(
                    "{me} could not keep the proposal ({e:#}). Propose again in a minute."
                ),
                retry_after_s: 60,
                waiting: None,
            };
        }
        drop(peers);
        self.show_proposals(&book);
        self.alert(&settings, Alert::Proposal);
        let wait = match kinds.len() {
            1 => "waits",
            _ => "wait",
        };
        self.ui.info(format!(
            "{from_name} proposed {}, which {wait} for you to accept or reject.",
            kinds_said(&kinds)
        ));
        Answer::Taken { id }
    }

    /// Logs that a proposal from `from` was turned away, and why: at most
    /// once a minute for each computer, with how many more were since.
    fn log_turned_away(&self, from: InstanceId, from_name: &str, why: &str) {
        let mut quiet = self
            .proposals
            .quiet
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match quiet.line(from, now_ms()) {
            None => {}
            Some(0) => info!("turned away a proposal from {from_name}: {why}"),
            Some(n) => info!(
                "turned away a proposal from {from_name}: {why}, and {n} more since the last \
                 line about it"
            ),
        }
    }

    async fn heard_of(&self, from: InstanceId, id: ProposalId) -> Option<Heard> {
        let book = self.proposals.book.lock().await;
        let projects = self.shared.projects.read().await;
        book.received(from, id).map(|r| r.heard(&projects))
    }

    /// Takes back what of it still waits. What was decided stays decided.
    async fn withdrawn(&self, from: InstanceId, id: ProposalId) -> Option<Heard> {
        let mut book = self.proposals.book.lock().await;
        let projects = self.shared.projects.read().await.clone();
        let r = book.received_mut(from, id)?;
        let mut taken_back = Vec::new();
        for item in r.items.iter_mut().filter(|i| i.state.waiting()) {
            item.state = State::Withdrawn;
            taken_back.push(item_name(item, &projects));
        }
        let heard = r.heard(&projects);
        if taken_back.is_empty() {
            return Some(heard);
        }
        r.finish(now_ms());
        let from_name = r.from_name.clone();
        self.keep_or_log(&book);
        self.show_proposals(&book);
        self.ui.info(format!(
            "{from_name} took back what it proposed: {}.",
            name_list(&taken_back)
        ));
        Some(heard)
    }
}

/// What the proposing computer hears when items can't be proposed.
fn turned_away(problems: &[ItemProblem], of: usize, me: &str) -> String {
    let which = match (problems.len(), of) {
        (1, 1) => "The item".to_string(),
        (1, _) => "One of the items".to_string(),
        (n, m) if n == m => format!("All {n} items"),
        (n, m) => format!("{n} of the {m} items"),
    };
    format!(
        "{which} can't be proposed to {me}, so none of the proposal reached its user. Fix \
         what each problem says, then propose again."
    )
}
