//! What a program waits for: runs that end on a paired computer, and this
//! computer's own transfers as they start and end. A first request gets a
//! position at the end, and each reply the next one.
use super::Core;
use crate::control::commands::names;
use crate::control::{http::Reply, transfer_pick::computer};
use crate::model::{Project, ProjectId};
use crate::protocol::{Request, Response};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Watch {
    computer: Option<String>,
    after: Option<Uuid>,
    timeout_seconds: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Transfers {
    after: Option<Uuid>,
    timeout_seconds: Option<u32>,
    #[serde(alias = "computer_id")]
    computer: Option<String>,
    #[serde(alias = "project_id")]
    project: Option<String>,
    flow: Option<String>,
    #[serde(default)]
    brief: bool,
}

/// The project that `given` names. One that isn't here goes by its id: a
/// program can wait for a project that comes with its first transfer.
fn project(here: &[Project], given: &str) -> Result<ProjectId, Reply> {
    let fits = |p: &&Project| names(given, &p.name, p.id);
    match here.iter().filter(fits).collect::<Vec<_>>()[..] {
        [one] => Ok(one.id),
        [] => given.trim().parse().map_err(|_| {
            let why = format!("There is no project `{given}` on this computer.");
            Reply::error(
                404,
                format!("{why} For one that is yet to come, give its id."),
            )
        }),
        _ => Err(Reply::error(
            409,
            format!("This computer has more than one project named `{given}`. Give its id."),
        )),
    }
}

fn unread(e: &serde_json::Error) -> String {
    format!(
        "This request can't be read: {e}. Send {{}} for a cursor, and then that cursor as \
         \"after\"."
    )
}

impl Core {
    pub(super) async fn transfer_events_reply(&self, bytes: &[u8]) -> Reply {
        if let Some(off) = self.transfers_off().await {
            return off;
        }
        let watch: Transfers = match serde_json::from_slice(bytes) {
            Ok(w) => w,
            Err(e) => return Reply::error(400, unread(&e)),
        };
        let wait = watch.timeout_seconds.unwrap_or(20);
        if wait > 25 {
            return Reply::error(400, "Use a timeout_seconds value from 0 to 25.");
        }
        if !matches!(watch.flow.as_deref(), None | Some("incoming" | "outgoing")) {
            return Reply::error(400, "Use incoming or outgoing for flow.");
        }
        let with = match &watch.computer {
            None => None,
            given => match computer(&self.shared.peers.read().await, given.as_deref()) {
                Ok(peer) => Some(peer.id),
                Err(reply) => return reply,
            },
        };
        let of = match &watch.project {
            None => None,
            Some(given) => match project(&self.shared.projects.read().await, given) {
                Ok(id) => Some(id),
                Err(reply) => return reply,
            },
        };
        let (cursor, missed, events) = self
            .shared
            .transfer_events
            .read(watch.after, Duration::from_secs(u64::from(wait)), |e| {
                with.is_none_or(|id| e.computer_id == id)
                    && of.is_none_or(|id| e.project_id == id)
                    && watch.flow.as_deref().is_none_or(|flow| flow == e.flow)
            })
            .await;
        if let Some(off) = self.transfers_off().await {
            return off;
        }
        let mut out = json!({"cursor":cursor, "missed":missed, "events":events});
        if !watch.brief {
            let rows = out["events"].as_array_mut().unwrap();
            let projects = self.shared.projects.read().await;
            for (value, e) in rows.iter_mut().zip(&events) {
                value["project"] = json!(
                    projects
                        .iter()
                        .find(|p| p.id == e.project_id)
                        .map(|p| &p.name)
                );
            }
            drop(projects);
            let peers = self.shared.peers.read().await;
            for (value, e) in rows.iter_mut().zip(&events) {
                value["computer"] = json!(
                    peers
                        .iter()
                        .find(|p| p.id == e.computer_id)
                        .map(|p| &p.name)
                );
            }
        }
        Reply::json(200, &out)
    }

    pub(super) async fn events_reply(&self, bytes: &[u8]) -> Reply {
        let watch: Watch = match serde_json::from_slice(bytes) {
            Ok(w) => w,
            Err(e) => return Reply::error(400, unread(&e)),
        };
        let wait = watch.timeout_seconds.unwrap_or(20);
        if wait > 25 {
            return Reply::error(400, "Use a timeout_seconds value from 0 to 25.");
        }
        let peer = match computer(&self.shared.peers.read().await, watch.computer.as_deref()) {
            Ok(peer) => peer.clone(),
            Err(reply) => return reply,
        };
        let read = async {
            let mut conn = self.connect(peer.id).await?;
            match conn.request(&Request::Status).await? {
                Response::Status {
                    run_events: true, ..
                } => {}
                Response::Refused { reason } => anyhow::bail!("{reason}"),
                _ => anyhow::bail!(
                    "Update Project Transfer on {} to listen for command runs.",
                    peer.name
                ),
            }
            conn.request(&Request::RunEvents {
                after: watch.after,
                wait,
            })
            .await
        };
        match tokio::time::timeout(Duration::from_secs(u64::from(wait) + 10), read).await {
            Ok(Ok(Response::RunEvents {
                cursor,
                events,
                missed,
            })) => Reply::json(
                200,
                &json!({
                    "computer":peer.name, "computer_id":peer.id, "cursor":cursor, "missed":missed, "events":events
                }),
            ),
            Ok(Ok(Response::Refused { reason })) => Reply::error(403, reason),
            Ok(Ok(_)) => Reply::error(502, "Unexpected reply to the event request."),
            Ok(Err(e)) => Reply::error(502, format!("{e:#}")),
            Err(_) => Reply::error(504, "No response. Try again with the same cursor."),
        }
    }
}
