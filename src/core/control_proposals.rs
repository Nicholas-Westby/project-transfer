//! The control API's proposals: `POST /v1/proposals` proposes commands to
//! a paired computer, `GET /v1/proposals` lists what this computer's
//! programs proposed, `GET /v1/proposals/<id>` asks how one went and
//! `DELETE /v1/proposals/<id>` takes back what of it still waits. The
//! computer it goes to holds every item to its rules again, and its user
//! decides.

use super::Core;
use super::proposed_send::Withdrawn;
use crate::control::brief;
use crate::control::http::{Reply, Request};
use crate::control::proposal_body::ProposalBody;
use crate::control::proposal_find::{There, computer, find, problems_reply};
use crate::control::proposal_said::{answer, later, taken};
use crate::control::proposal_steps::names_project;
use crate::control::query::{BRIEF, Query};
use crate::proposals::{Answer, ProposalId, Proposed, ProposedItem};
use crate::protocol::{Request as Ask, Response};
use serde_json::json;

/// Whether `path` is one of the proposals' routes.
pub(super) fn routed(path: &str) -> bool {
    path == "/v1/proposals" || path.starts_with("/v1/proposals/")
}

impl Core {
    pub(super) async fn proposals_reply(&self, method: &str, req: &Request) -> Reply {
        let one = req.path.strip_prefix("/v1/proposals/");
        let brief = match method {
            "GET" => match Query::read(&req.query, &[BRIEF]) {
                Ok(query) => query.brief(),
                Err(reply) => return reply,
            },
            _ => false,
        };
        let short = |reply: Reply| match brief {
            true => brief::reworked(reply, |full| Ok(brief::proposals(&full))),
            false => reply,
        };
        match (method, one) {
            ("POST", None) => self.propose_reply(&req.body).await,
            ("GET", None) => short(self.sent_list_reply().await),
            ("GET", Some(id)) => match proposal_id(id) {
                Ok(id) => short(self.sent_reply(id).await),
                Err(reply) => reply,
            },
            ("DELETE", Some(id)) => match proposal_id(id) {
                Ok(id) => self.withdraw_reply(id).await,
                Err(reply) => reply,
            },
            (_, None) => Reply::error(405, "Use POST or GET for /v1/proposals."),
            (_, Some(_)) => Reply::error(405, "Use GET or DELETE for a proposal."),
        }
    }

    async fn propose_reply(&self, body: &[u8]) -> Reply {
        let body = match ProposalBody::read(body) {
            Ok(body) => body,
            Err(reply) => return reply,
        };
        let peers = self.shared.peers.read().await.clone();
        let peer = match computer(&peers, body.computer.as_deref()) {
            Ok(peer) => peer.clone(),
            Err(reply) => return reply,
        };
        let name = &peer.name;
        let unreached = |e: anyhow::Error| {
            self.ui.warn(format!(
                "A program on this computer proposed commands to {name}: {e:#}"
            ));
            Reply::error(502, format!("{e:#}"))
        };
        let mut reached = match self.reach_for_proposals(&peer).await {
            Ok(reached) => reached,
            Err(e) => return unreached(e),
        };
        let mut held = self.held_there(&peer, &reached.projects).await;
        let there = There {
            name,
            projects: &reached.projects,
            offered: &reached.offered,
            both: reached.groups.then_some(held.as_slice()),
            options: reached.options,
            reasons: reached.reasons,
            project_edits: reached.project_edits,
        };
        let (wire, kept): (Vec<_>, Vec<_>) = match find(&body.items, &there) {
            Ok(found) => found.into_iter().unzip(),
            Err(problems) => {
                let lead = "Nothing was proposed, as not every item names what is there.";
                return problems_reply(lead, &problems, &body.items);
            }
        };
        // It hears of no project here but the ones it is to move rows in
        // or to find a chain's steps in.
        held.retain(|h| {
            let finds = |i: &ProposedItem| match i.what {
                Proposed::Groups(_) => i.project == h.project,
                _ => names_project(i, &reached.projects, h.project),
            };
            reached.groups && wire.iter().any(finds)
        });
        let ask = Ask::Propose { items: wire, held };
        let said = reached.conn.request(&ask).await;
        reached.conn.close().await;
        let answered = match said {
            Ok(Response::Proposal(answered)) => answered,
            Ok(Response::Refused { reason }) => return Reply::error(502, reason),
            Ok(_) => {
                return unreached(anyhow::anyhow!(
                    "{name} answered with something else. Update Project Transfer on both \
                     computers."
                ));
            }
            Err(e) => {
                return unreached(anyhow::anyhow!(
                    "The connection was lost as {name} took the proposal in ({e:#}). It may \
                     have it: propose again, and if one waits there, the answer says so with \
                     its id."
                ));
            }
        };
        match answered {
            Answer::Taken { id } => {
                let sent = self.record_sent(id, &peer, kept).await;
                let mut out = answer(&sent, None);
                let mut said = taken(&sent);
                if !reached.preferences.is_empty() {
                    said.push_str(&format!(
                        " How {name}'s user likes proposals is in `proposal_preferences`: if \
                         this one doesn't follow it, withdraw it and propose again."
                    ));
                    out["proposal_preferences"] = json!(reached.preferences);
                }
                out["stdout"] = json!(said);
                Reply::json(202, &out)
            }
            Answer::Bad { reason, problems } => match problems.is_empty() {
                true => Reply::error(400, reason),
                false => problems_reply(&reason, &problems, &body.items),
            },
            Answer::Later {
                reason,
                retry_after_s,
                waiting,
            } => {
                // So the program can ask about the one that waits, also
                // when this computer never heard that it was taken in.
                if let Some(id) = waiting {
                    self.recover_sent(id, &peer).await;
                }
                later(&reason, retry_after_s, waiting)
            }
            Answer::Off { reason } => Reply::error(403, reason),
        }
    }

    async fn sent_list_reply(&self) -> Reply {
        let book = self.proposals.book.lock().await;
        let listed: Vec<serde_json::Value> = book
            .sent
            .iter()
            .rev()
            .map(|s| {
                let mut entry = answer(s, None);
                entry["asked_now"] = json!(false);
                entry
            })
            .collect();
        let stdout = match listed.len() {
            0 => "No program on this computer proposed commands in the last day, or none \
                  is still waiting."
                .to_string(),
            n => format!(
                "{n} proposal{} from programs on this computer, newest first, as the other \
                 computers last said. GET /v1/proposals/<id> asks one of them now.",
                if n == 1 { "" } else { "s" }
            ),
        };
        Reply::json(200, &json!({ "proposals": listed, "stdout": stdout }))
    }

    async fn sent_reply(&self, id: ProposalId) -> Reply {
        match self.ask_about(id).await {
            None => unknown(id),
            Some(Ok(sent)) => Reply::json(200, &answer(&sent, None)),
            Some(Err((sent, why))) => Reply::json(200, &answer(&sent, Some(&why))),
        }
    }

    async fn withdraw_reply(&self, id: ProposalId) -> Reply {
        match self.withdraw_sent(id).await {
            Ok(Withdrawn::Unknown) => unknown(id),
            Ok(Withdrawn::Done(0, sent)) => {
                let out = answer(&sent, None);
                let said = out["stdout"].as_str().unwrap_or_default();
                Reply::json(
                    409,
                    &json!({
                        "error": format!("Nothing was withdrawn: none of it was waiting. {said}"),
                        "proposal": out,
                    }),
                )
            }
            Ok(Withdrawn::Done(n, sent)) => {
                let mut out = answer(&sent, None);
                let said = out["stdout"].as_str().unwrap_or_default().to_string();
                let to = &sent.to_name;
                let withdrew = match n {
                    1 => format!("Withdrew 1 item, which no longer shows on {to}."),
                    n => format!("Withdrew {n} items, which no longer show on {to}."),
                };
                out["stdout"] = json!(format!("{withdrew} {said}"));
                Reply::json(200, &out)
            }
            Err(e) => {
                let e = format!("{e:#}");
                let stop = if e.ends_with(['.', '!', '?']) {
                    ""
                } else {
                    "."
                };
                Reply::error(
                    502,
                    format!("{e}{stop} Nothing was withdrawn: ask again once it can be reached."),
                )
            }
        }
    }
}

fn proposal_id(given: &str) -> Result<ProposalId, Reply> {
    ProposalId::parse_str(given.trim()).map_err(|_| {
        Reply::error(
            404,
            "There is no such proposal: its id is the one POST /v1/proposals answered with. \
             GET /v1/proposals lists them.",
        )
    })
}

fn unknown(id: ProposalId) -> Reply {
    Reply::error(
        404,
        format!(
            "This computer knows no proposal {id}. GET /v1/proposals lists the ones it knows; \
             it forgets one a day after it is decided."
        ),
    )
}
