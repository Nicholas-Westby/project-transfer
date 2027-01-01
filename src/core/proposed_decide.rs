//! This computer's user accepts or rejects what a paired computer
//! proposed. Accepting saves what the sheet showed, held to the rules as
//! things are then: the command a change is to may have changed since, a
//! command of the same name come, or an input type its user made changed
//! or gone from their Settings. What can't be accepted keeps waiting, with
//! the reason beside it. A decision that reaches a proposal after it ended
//! another way, taken back say, saves nothing, and the window says so.
//!
//! By default a new command runs for the proposer alone, and stays
//! on this computer as every command that runs for others does; a change
//! keeps who may run the command. Either way what runs is the text
//! accepted, by its hash (`remote_commands::edited_here`).

use super::Core;
use super::commands::live_command;
use super::projects::project;
use super::proposed_apply::{By, apply};
use super::proposed_grant::grant;
use crate::input_types::CustomType;
use crate::model::{CommandId, Project};
use crate::proposals::ended::{self, How};
use crate::proposals::{
    Decide, Decision, Item, ProposalId, Received, State, What, item_name, kinds_said, shown,
    tidy_reply,
};
use crate::transfer::projects::now_ms;
use anyhow::bail;

/// What the activity strip calls the items that were rejected together: one
/// by its name, as it does one that was accepted, and several by their kinds.
fn said(rejected: &[&Item], projects: &[Project]) -> Option<String> {
    let name = |i: &Item| item_name(i, projects);
    Some(match rejected {
        [] => return None,
        [one] => match one.what {
            What::New(_) => format!("the new command {}", name(one)),
            What::NewChain(_) => format!("the new chain {}", name(one)),
            What::Groups(_) | What::Ignores(_) => kinds_said(&[one.kind()]),
            _ => name(one),
        },
        more => kinds_said(&more.iter().map(|i| i.kind()).collect::<Vec<_>>()),
    })
}

impl Core {
    pub(super) async fn decide_proposal(&self, d: Decide) -> anyhow::Result<()> {
        let mut book = self.proposals.book.lock().await;
        let paired = !self.paired_among(&[d.from]).await.is_empty();
        let Some(r) = book.received_mut(d.from, d.id) else {
            let why = "the computer that made the proposal was unpaired";
            return self.too_late(d.id, How::Unpaired, why);
        };
        // None of what it decides waits: it came after the proposal
        // ended. Ended by a decision here, it was decided already; ended any
        // other way, nothing of it was saved.
        if !d.items.iter().any(|(at, _)| waits_at(r, *at)) {
            let how = ended::how(r);
            let why = match how {
                How::Decided => return Ok(()),
                How::Withdrawn => format!("{} took its proposal back", r.from_name),
                How::TurnedAway => "proposals were turned off, which turned it away".into(),
                How::Unpaired => "the computer that made the proposal was unpaired".into(),
            };
            return self.too_late(d.id, how, &why);
        }
        let from_name = r.from_name.clone();
        r.reply = tidy_reply(&d.reply);
        // As the user's Settings have them now: what the sheet showed.
        let custom = self.shared.settings.read().await.input_types.clone();
        let mut rejected = Vec::new();
        // In the order they were proposed: a chain can run a command that
        // an item before it adds. What changes a project goes last, as what
        // the sheet showed of its other items has its name and folders in it.
        let mut items: Vec<_> = d.items.iter().collect();
        items.sort_by_key(|(_, decision)| matches!(decision, Decision::Project { .. }));
        for (at, decision) in items {
            if !waits_at(r, *at) {
                continue;
            }
            let decided = match decision {
                Decision::Reject(reason) => {
                    r.items[*at].rejection_reason = tidy_reply(reason);
                    rejected.push(*at);
                    Ok(State::Rejected)
                }
                _ if !paired => Err(format!(
                    "{from_name} is no longer paired with this computer, so nothing it \
                     proposed can be accepted. Reject it."
                )),
                Decision::Accept { shown } if matches!(r.items[*at].what, What::Groups(_)) => {
                    self.accept_groups(r, *at, shown).await
                }
                Decision::Project { shown, folder } => {
                    let item = &r.items[*at];
                    self.accept_project(&from_name, item, shown, folder.as_deref())
                        .await
                }
                Decision::Rules { shown, without } => {
                    self.accept_ignores(r, *at, shown, without).await
                }
                _ => {
                    let accepted = self.accept(r, *at, decision, &custom).await;
                    accepted.map(|command| State::Accepted { command })
                }
            };
            let item = &mut r.items[*at];
            item.problem = None;
            match decided {
                Ok(state) => item.state = state,
                Err(why) => item.problem = Some(why),
            }
        }
        let rejected: Vec<&Item> = rejected.iter().map(|at| &r.items[*at]).collect();
        let rejected = said(&rejected, &self.shared.projects.read().await);
        let deleted = r.items.iter().any(|i| {
            matches!(i.what, What::Delete { .. }) && matches!(i.state, State::Accepted { .. })
        });
        r.finish(now_ms());
        self.keep_or_log(&book);
        self.show_proposals(&book);
        drop(book);
        if deleted
            || d.items
                .iter()
                .any(|(_, d)| matches!(d, Decision::Revise(_)))
        {
            self.stop_runs_taken_back().await;
        }
        if let Some(rejected) = rejected {
            self.ui
                .info(format!("Rejected {rejected}, as proposed by {from_name}."));
        }
        Ok(())
    }

    /// A decision that reached a proposal after it ended `how`, for `why`:
    /// nothing of it was saved, which the window says.
    fn too_late(&self, id: ProposalId, how: How, why: &str) -> anyhow::Result<()> {
        self.ui
            .update(|s| ended::too_late(&mut s.proposals_ended, id, how));
        bail!("Nothing you decided was saved: {why} before your decision reached it.")
    }

    /// Saves what accepting the item of `r` at `at` makes, its input types
    /// as `custom`, the user's Settings, has them, or says why it can't.
    async fn accept(
        &self,
        r: &Received,
        at: usize,
        decision: &Decision,
        custom: &[CustomType],
    ) -> Result<CommandId, String> {
        let mut made = None;
        let mut deleted_chain = false;
        let peers = self.shared.peers.read().await;
        let peer = peers.iter().find(|p| p.id == r.from);
        let allows = peer.map(|p| p.allows).unwrap_or_default();
        drop(peers);
        let done = self
            .edit_in_place(|all, library| {
                let now = shown(r, at, all, custom);
                if let Some(why) = now.as_ref().and_then(|s| s.unacceptable()) {
                    return Err(why);
                }
                if let Some(why) = now.as_ref().and_then(|s| s.chain.as_ref()?.waits()) {
                    return Err(why);
                }
                deleted_chain = matches!(r.items[at].what, What::Delete { .. })
                    && now.as_ref().is_some_and(|s| s.chain.is_some());
                let saved = match decision {
                    Decision::Accept { shown } if now.as_ref().map_or("", |s| &s.hash) == shown => {
                        now.map(|s| s.after)
                    }
                    Decision::Revise(rev) => {
                        Some(rev.check(&r.items[at].what, now.as_ref().ok_or(CHANGED)?, custom)?)
                    }
                    _ => return Err(CHANGED.into()),
                };
                let by = By {
                    id: r.from,
                    name: &r.from_name,
                    allows,
                };
                let (id, said) = apply(all, r, at, saved, by)?;
                let item = &r.items[at];
                let said = grant(all, library, (item, id), decision, by, said)?;
                if matches!(item.what, What::ChangeChain(_)) {
                    let c = live_command(project(all, item.project)?, id)?;
                    if c.linked_to.is_some() {
                        super::chain_library::publish(all, library, item.project, id)?;
                    }
                }
                made = Some(id);
                Ok(said)
            })
            .await;
        match (done, made) {
            (Ok(()), Some(id)) => {
                // Its row and Stop button have gone, even for a local run.
                if deleted_chain {
                    self.runs.stop(id);
                }
                let item = &r.items[at];
                let group = match decision {
                    Decision::Revise(r) => &r.group,
                    _ => &item.options.group,
                };
                if !group.is_empty() {
                    self.put_in_group(item.project, id, group).await;
                }
                Ok(id)
            }
            (Err(e), _) => Err(format!("{e:#}")),
            (Ok(()), None) => Err(CHANGED.into()),
        }
    }
}

pub(super) const CHANGED: &str = "This changed since it showed. Look it over again.";

fn waits_at(r: &Received, at: usize) -> bool {
    r.items.get(at).is_some_and(|i| i.state.waiting())
}
