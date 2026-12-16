//! Long poll for completed runs on a paired host. A first request gets
//! a position at the end, then each reply supplies the next position.
use super::Core;
use crate::control::{http::Reply, transfer_pick::computer};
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

impl Core {
    pub(super) async fn events_reply(&self, bytes: &[u8]) -> Reply {
        let watch: Watch = match serde_json::from_slice(bytes) {
            Ok(w) => w,
            Err(e) => return Reply::error(400, format!("Invalid event request. {e}")),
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
