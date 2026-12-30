//! `GET /v1/groups?computer=…` and `GET /v1/ignores`: how a paired
//! computer arranges the commands of the projects both have, and which
//! files it leaves out of their transfers, for a program here to propose
//! edits of it (`control_proposals`). That computer decides what it tells
//! (`proposals::layout`), and is asked each time: nothing of it is kept.

use super::Core;
use crate::control::groups_there::listed;
use crate::control::http::Reply;
use crate::control::ignores_there;
use crate::control::proposal_find::computer;
use crate::model::Peer;
use crate::proposals::{Between, Held, Layout, Layouts};
use crate::protocol::{ProjectSummary, Request, Response};
use serde_json::json;

/// What a paired computer told of the projects both have.
struct ToldThere {
    peer: Peer,
    projects: Vec<ProjectSummary>,
    layouts: Vec<Layout>,
    /// How its user likes proposed commands to be made.
    preferences: String,
}

/// Says that the version of the app on `name` can't tell its `what`.
fn too_old(name: &str, what: &str) -> Reply {
    Reply::error(
        502,
        format!(
            "The version of Project Transfer on {name} can't list its {what}. Ask its user to \
             update Project Transfer on {name}, then try again."
        ),
    )
}

impl Core {
    pub(super) async fn groups_there_reply(&self, given: &str) -> Reply {
        let told = match self.layouts_there(Some(given), "command groups").await {
            Ok(told) => told,
            Err(reply) => return reply,
        };
        let peer = &told.peer;
        let mut out = listed(&peer.name, peer.id, &told.projects, &told.layouts);
        if !told.preferences.is_empty() {
            out["proposal_preferences"] = json!(told.preferences);
        }
        Reply::json(200, &out)
    }

    /// `GET /v1/ignores`: the ignore rules of a paired computer, the only
    /// one where the program names none.
    pub(super) async fn ignores_there_reply(&self, given: Option<&str>) -> Reply {
        let told = match self.layouts_there(given, "ignore rules").await {
            Ok(told) => told,
            Err(reply) => return reply,
        };
        let name = &told.peer.name;
        match ignores_there::listed(name, told.peer.id, &told.projects, &told.layouts) {
            Some(out) => Reply::json(200, &out),
            None => too_old(name, "ignore rules"),
        }
    }

    /// Asks the computer that `given` names for its command groups and
    /// ignore rules in the projects both have.
    async fn layouts_there(&self, given: Option<&str>, what: &str) -> Result<ToldThere, Reply> {
        let peers = self.shared.peers.read().await.clone();
        let peer = computer(&peers, given)?;
        let name = &peer.name;
        let mut reached = match self.reach_for_proposals(peer).await {
            Ok(reached) => reached,
            Err(e) => return Err(Reply::error(502, format!("{e:#}"))),
        };
        if !reached.groups {
            return Err(too_old(name, what));
        }
        let projects = self.held_there(peer, &reached.projects).await;
        let ask = Request::CommandGroups { projects };
        let said = reached.conn.request(&ask).await;
        reached.conn.close().await;
        let layouts = match said {
            Ok(Response::CommandGroups(Layouts::Of(layouts))) => layouts,
            Ok(Response::CommandGroups(Layouts::Off { reason })) => {
                return Err(Reply::error(403, reason));
            }
            Ok(Response::Refused { reason }) => return Err(Reply::error(502, reason)),
            Ok(_) => {
                return Err(Reply::error(
                    502,
                    format!(
                        "{name} answered with something else. Update Project Transfer on both \
                         computers."
                    ),
                ));
            }
            Err(e) => return Err(Reply::error(502, format!("{e:#}"))),
        };
        Ok(ToldThere {
            peer: peer.clone(),
            projects: reached.projects,
            layouts,
            preferences: reached.preferences,
        })
    }

    /// The projects this computer has of those that `peer` lists, as it
    /// shows `peer` that it has them. It says nothing of its other
    /// projects, and nothing by which `peer` could show that it has one.
    pub(super) async fn held_there(&self, peer: &Peer, there: &[ProjectSummary]) -> Vec<Held> {
        let between = Between {
            asker: &self.shared.identity.fingerprint(),
            asked: &peer.fingerprint,
        };
        let projects = self.shared.projects.read().await;
        let both = projects
            .iter()
            .filter(|p| there.iter().any(|t| t.id == p.id));
        both.map(|p| Held::show(p, between)).collect()
    }
}
