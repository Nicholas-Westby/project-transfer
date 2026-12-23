//! `GET /v1/groups?computer=…`: how a paired computer arranges the
//! commands of the projects both have, for a program here to propose edits
//! of it (`control_proposals`). That computer decides what it tells
//! (`proposals::layout`), and is asked each time: nothing of it is kept.

use super::Core;
use crate::control::groups_there::listed;
use crate::control::http::Reply;
use crate::control::proposal_find::computer;
use crate::model::Peer;
use crate::proposals::{Between, Held, Layouts};
use crate::protocol::{ProjectSummary, Request, Response};

impl Core {
    pub(super) async fn groups_there_reply(&self, given: &str) -> Reply {
        let peers = self.shared.peers.read().await.clone();
        let peer = match computer(&peers, Some(given)) {
            Ok(peer) => peer,
            Err(reply) => return reply,
        };
        let name = &peer.name;
        let mut reached = match self.reach_for_proposals(peer).await {
            Ok(reached) => reached,
            Err(e) => return Reply::error(502, format!("{e:#}")),
        };
        if !reached.groups {
            return Reply::error(
                502,
                format!(
                    "The version of Project Transfer on {name} can't list its command groups. \
                     Ask its user to update Project Transfer on {name}, then try again."
                ),
            );
        }
        let projects = self.held_there(peer, &reached.projects).await;
        let ask = Request::CommandGroups { projects };
        let said = reached.conn.request(&ask).await;
        reached.conn.close().await;
        let layouts = match said {
            Ok(Response::CommandGroups(Layouts::Of(layouts))) => layouts,
            Ok(Response::CommandGroups(Layouts::Off { reason })) => {
                return Reply::error(403, reason);
            }
            Ok(Response::Refused { reason }) => return Reply::error(502, reason),
            Ok(_) => {
                return Reply::error(
                    502,
                    format!(
                        "{name} answered with something else. Update Project Transfer on both \
                         computers."
                    ),
                );
            }
            Err(e) => return Reply::error(502, format!("{e:#}")),
        };
        Reply::json(200, &listed(name, peer.id, &reached.projects, &layouts))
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
