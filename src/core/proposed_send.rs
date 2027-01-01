//! Proposals this computer's programs made to paired computers: sent
//! through the control API, kept in `proposals.json`, and asked about
//! until decided. The other computer never calls back, as it may have no
//! way to reach this one, so this computer asks: whenever a program does,
//! and every so often while one waits, to say in the window what was
//! decided.

use super::Core;
use crate::control::proposal_said::decided;
use crate::model::{InstanceId, Peer};
use crate::net::{Connection, UNPAIRED};
use crate::proposals::{
    ASK_AGAIN_SECS, Heard, Kind, MAX_ITEMS, MAX_LABEL_CHARS, ProposalId, Sent, SentItem,
    kinds_said, tidy,
};
use crate::protocol::{ProjectSummary, RemoteCommand, Request, Response};
use crate::transfer::projects::now_ms;
use anyhow::bail;
use std::time::Duration;

/// What the computer a proposal goes to said of itself just now.
pub(super) struct Reached {
    pub conn: Connection,
    pub projects: Vec<ProjectSummary>,
    pub offered: Vec<RemoteCommand>,
    /// Whether it tells its command groups and lets any command in them be
    /// moved, which an older version doesn't.
    pub groups: bool,
    /// Whether it takes options and ignore rules, which an older version
    /// doesn't.
    pub options: bool,
    /// Whether it takes a reason, for which an older version has a note.
    pub reasons: bool,
    pub project_edits: bool,
    /// How its user likes proposed commands to be made.
    pub preferences: String,
}

/// What the other computer said of a proposal this one made.
enum Said {
    /// Where it stands, or None when that computer knows no such proposal.
    Heard(Option<Heard>),
    /// That computer no longer pairs with this one.
    Unpaired,
}

/// What became of a request to withdraw.
pub(super) enum Withdrawn {
    /// This computer knows no such proposal.
    Unknown,
    /// How many items were taken back, and the proposal as it is now.
    Done(usize, Sent),
}

impl Core {
    /// Connects to `peer` and hears what it says of itself, for a proposal:
    /// what it can be told is wrong, as an error in words.
    pub(super) async fn reach_for_proposals(&self, peer: &Peer) -> anyhow::Result<Reached> {
        let name = &peer.name;
        let mut conn = self.connect(peer.id).await?;
        match conn.request(&Request::Status).await? {
            Response::Status {
                projects,
                remote_commands,
                proposals: true,
                command_groups,
                proposal_options,
                proposal_reasons,
                proposal_projects,
                proposal_preferences,
                ..
            } => Ok(Reached {
                conn,
                projects,
                offered: remote_commands.unwrap_or_default(),
                groups: command_groups,
                options: proposal_options,
                reasons: proposal_reasons,
                project_edits: proposal_projects,
                preferences: proposal_preferences,
            }),
            Response::Status { .. } => bail!(
                "{name} runs a version of Project Transfer that doesn't take proposed commands. \
                 Ask its user to update it, then propose again."
            ),
            Response::Refused { reason } => bail!("{reason}"),
            _ => bail!(
                "{name} answered the status request with something else. Update Project \
                 Transfer on both computers."
            ),
        }
    }

    /// Keeps a proposal the other computer took in, and says so.
    pub(super) async fn record_sent(
        &self,
        id: ProposalId,
        peer: &Peer,
        items: Vec<SentItem>,
    ) -> Sent {
        let now = now_ms();
        let sent = Sent {
            id,
            to: peer.id,
            to_name: peer.name.clone(),
            at_ms: now,
            items,
            reply: String::new(),
            heard_at_ms: Some(now),
            done_at_ms: None,
            gone: false,
            unpaired: false,
        };
        let mut book = self.proposals.book.lock().await;
        book.sent.push(sent.clone());
        self.keep_or_log(&book);
        drop(book);
        self.proposals.sent_one.notify_one();
        let kinds: Vec<Kind> = sent.items.iter().map(|i| i.kind).collect();
        let wait = match kinds.len() {
            1 => "waits",
            _ => "wait",
        };
        self.ui.info(format!(
            "A program on this computer proposed {} to {}, which {wait} for its user to accept \
             or reject.",
            kinds_said(&kinds),
            peer.name
        ));
        sent
    }

    /// Keeps proposal `id`, which `peer` says waits from this computer,
    /// when this one has lost it: the connection dropped as the other took
    /// it in, before the answer came. A program told of it can then ask
    /// about it and withdraw it.
    pub(super) async fn recover_sent(&self, id: ProposalId, peer: &Peer) {
        let _turn = self.proposals.asking_about(id).lock_owned().await;
        if self
            .proposals
            .book
            .lock()
            .await
            .sent
            .iter()
            .any(|s| s.id == id)
        {
            return;
        }
        let heard = match self.ask_there(peer.id, Request::ProposalState { id }).await {
            Ok(Said::Heard(Some(heard))) if heard.about.len() == heard.items.len() => heard,
            _ => return,
        };
        // Its names are that computer's words: held to what they could be.
        let items = heard.about.iter().take(MAX_ITEMS).map(|i| SentItem {
            project_name: tidy(&i.project_name, MAX_LABEL_CHARS),
            name: tidy(&i.name, MAX_LABEL_CHARS),
            state: crate::proposals::State::Waiting,
            rejection_reason: String::new(),
            ..i.clone()
        });
        let sent = self.record_sent(id, peer, items.collect()).await;
        let here = self.shared.projects.read().await.clone();
        let mut book = self.proposals.book.lock().await;
        if let Some(s) = book.sent_mut(sent.id) {
            s.hear(&heard, now_ms(), &here);
            self.keep_or_log(&book);
        }
    }

    /// Asks the computer proposal `id` went to where it stands, and keeps
    /// what it says. None when this computer knows no such proposal; with
    /// the reason, what it heard last when the other can't be asked.
    pub(super) async fn ask_about(&self, id: ProposalId) -> Option<Result<Sent, (Sent, String)>> {
        let _turn = self.proposals.asking_about(id).lock_owned().await;
        let to = {
            let book = self.proposals.book.lock().await;
            book.sent.iter().find(|s| s.id == id)?.to
        };
        let heard = self.ask_there(to, Request::ProposalState { id }).await;
        let here = self.shared.projects.read().await.clone();
        let mut book = self.proposals.book.lock().await;
        let s = book.sent_mut(id)?;
        let now = now_ms();
        match heard {
            Ok(Said::Heard(Some(heard))) => {
                if s.hear(&heard, now, &here) {
                    self.ui.info(decided(s));
                }
            }
            Ok(said) if !s.gone => {
                s.gone = true;
                s.unpaired = matches!(said, Said::Unpaired);
                s.done_at_ms.get_or_insert(now);
                if s.unpaired {
                    self.ui.info(format!(
                        "{} is no longer paired with this computer, so what a program on this \
                         computer proposed to it no longer waits there.",
                        s.to_name
                    ));
                }
            }
            Ok(_) => {}
            Err(e) => return Some(Err((s.clone(), format!("{e:#}")))),
        }
        let out = s.clone();
        self.keep_or_log(&book);
        Some(Ok(out))
    }

    /// Takes back what of proposal `id` still waits.
    pub(super) async fn withdraw_sent(&self, id: ProposalId) -> anyhow::Result<Withdrawn> {
        let _turn = self.proposals.asking_about(id).lock_owned().await;
        let to = {
            let book = self.proposals.book.lock().await;
            match book.sent.iter().find(|s| s.id == id) {
                Some(s) => s.to,
                None => return Ok(Withdrawn::Unknown),
            }
        };
        let heard = self.ask_there(to, Request::WithdrawProposal { id }).await?;
        let here = self.shared.projects.read().await.clone();
        let mut book = self.proposals.book.lock().await;
        let Some(s) = book.sent_mut(id) else {
            return Ok(Withdrawn::Unknown);
        };
        let now = now_ms();
        let taken_back = match heard {
            Said::Heard(Some(heard)) => s.hear_withdrawn(&heard, now, &here),
            said => {
                s.gone = true;
                s.unpaired |= matches!(said, Said::Unpaired);
                s.done_at_ms.get_or_insert(now);
                0
            }
        };
        let out = s.clone();
        self.keep_or_log(&book);
        if taken_back > 0 {
            self.ui.info(format!(
                "A program on this computer withdrew what it proposed to {} and was still \
                 waiting.",
                out.to_name
            ));
        }
        Ok(Withdrawn::Done(taken_back, out))
    }

    /// Asks `to` about a proposal this computer made.
    async fn ask_there(&self, to: InstanceId, req: Request) -> anyhow::Result<Said> {
        let mut conn = self.connect(to).await?;
        let answer = conn.request(&req).await;
        conn.close().await;
        match answer? {
            Response::ProposalState(heard) => Ok(Said::Heard(heard)),
            // What its gate answers a computer it doesn't know.
            Response::Refused { reason } if reason == UNPAIRED => Ok(Said::Unpaired),
            Response::Refused { reason } => bail!("{reason}"),
            _ => bail!(
                "{} answered with something else. Update Project Transfer on both computers.",
                conn.peer_name()
            ),
        }
    }

    /// While a proposal this computer's programs made waits, asks about it
    /// every so often, so the window says when it is decided.
    pub(super) async fn watch_sent(&self) {
        loop {
            let waiting: Vec<ProposalId> = {
                let mut book = self.proposals.book.lock().await;
                if book.forget_old(now_ms(), &self.paired_ids().await) {
                    self.keep_or_log(&book);
                    self.show_proposals(&book);
                }
                book.sent
                    .iter()
                    .filter(|s| s.waiting())
                    .map(|s| s.id)
                    .collect()
            };
            if waiting.is_empty() {
                self.proposals.sent_one.notified().await;
                continue;
            }
            for id in waiting {
                if let Some(Err((_, why))) = self.ask_about(id).await {
                    tracing::debug!("could not ask about proposal {id}: {why}");
                }
            }
            let every = Duration::from_secs(ASK_AGAIN_SECS);
            tokio::select! {
                _ = tokio::time::sleep(every) => {}
                _ = self.proposals.sent_one.notified() => {}
            }
        }
    }
}
