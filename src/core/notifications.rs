//! POST /v1/notify waits for confirmation from the paired app. No retry
//! after sending: if the connection drops, the message may have arrived.
use super::{Core, lock};
use crate::control::{http::Reply, transfer_pick::computer};
use crate::model::{InstanceId, Peer, Sounds};
use crate::notifications::{Delivery, Kind, Notification, Preferences, Received, Sound};
use crate::protocol::{Request, Response};
use crate::transfer::projects::now_ms;
use serde::Deserialize;
use serde_json::json;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    computer: Option<String>,
    #[serde(default, rename = "type")]
    kind: Kind,
    subject: String,
    message: String,
}

impl Core {
    pub(super) async fn set_notifications(&self, prefs: Preferences) -> anyhow::Result<()> {
        self.update_settings(|s| s.notifications = prefs).await?;
        if !prefs.enabled || prefs.sound == Sound::Silent {
            self.speaker.hush_notifications();
        }
        Ok(())
    }

    pub(super) async fn notify_reply(&self, bytes: &[u8]) -> Reply {
        let body: Body = match serde_json::from_slice(bytes) {
            Ok(b) => b,
            Err(e) => {
                return Reply::error(400, format!("Invalid notification. {e}. See GET /v1/help."));
            }
        };
        let note = Notification {
            kind: body.kind,
            subject: body.subject,
            message: body.message,
        };
        let note = match note.checked() {
            Ok(note) => note,
            Err(why) => return Reply::error(400, why),
        };
        let peer = match computer(&self.shared.peers.read().await, body.computer.as_deref()) {
            Ok(peer) => peer.clone(),
            Err(reply) => return reply,
        };
        let name = &peer.name;
        let send = self.send_notification(&peer, note);
        let result = match tokio::time::timeout(Duration::from_secs(15), send).await {
            Err(_) => {
                return Reply::error(
                    504,
                    format!(
                        "No reply from {name} after 15 seconds. The notification may have arrived."
                    ),
                );
            }
            Ok(Err(e)) => return Reply::error(502, format!("{e:#}")),
            Ok(Ok(result)) => result,
        };
        match result {
            Delivery::Received(id) => {
                let summary = format!("Delivered a notification to {name}.");
                self.ui.info(&summary);
                let out = json!({
                    "id": id,
                    "computer": name,
                    "computer_id": peer.id,
                    "type": body.kind,
                    "delivered": true,
                    "stdout": summary
                });
                Reply::json(200, &out)
            }
            Delivery::Disabled => Reply::error(
                403,
                format!("{name} has turned off notifications from paired computers in Settings."),
            ),
            Delivery::Invalid(why) => Reply::error(400, why),
            Delivery::Later { retry_after_s } => {
                let out = json!({
                    "error": format!("Too many notifications for {name}. Try again in {retry_after_s} seconds."),
                    "retry_after_seconds": retry_after_s
                });
                Reply::json(429, &out).after(retry_after_s)
            }
        }
    }

    async fn send_notification(&self, peer: &Peer, note: Notification) -> anyhow::Result<Delivery> {
        let mut conn = self.connect(peer.id).await?;
        let name = &peer.name;
        match conn.request(&Request::Status).await? {
            Response::Status {
                notifications: true,
                ..
            } => {}
            Response::Status { .. } => {
                anyhow::bail!("Update Project Transfer on {name} to receive notifications.")
            }
            Response::Refused { reason } => anyhow::bail!("{reason}"),
            _ => anyhow::bail!(
                "Unexpected status from {name}. Update Project Transfer on both computers."
            ),
        }
        let answer = conn.request(&Request::Notify(note)).await;
        conn.close().await;
        match answer {
            Ok(Response::Notification(result)) => Ok(result),
            Ok(Response::Refused { reason }) => anyhow::bail!("{reason}"),
            Ok(_) => anyhow::bail!("Unexpected notification reply from {name}."),
            Err(e) => anyhow::bail!(
                "Lost the connection to {name} ({e:#}). The notification may have arrived."
            ),
        }
    }

    pub(super) async fn receive_notification(
        &self,
        from: InstanceId,
        fingerprint: &str,
        note: Notification,
    ) -> Response {
        // Hold pairing and preferences through publication. Unpairing
        // removes this peer's messages under the same lock order.
        let peers = self.shared.peers.read().await;
        let Some(peer) = peers
            .iter()
            .find(|p| p.id == from && p.fingerprint == fingerprint)
        else {
            return Response::Refused {
                reason: crate::net::UNPAIRED.into(),
            };
        };
        let settings = self.shared.settings.read().await;
        if !settings.notifications.enabled {
            return Response::Notification(Delivery::Disabled);
        }
        let note = match note.checked() {
            Ok(note) => note,
            Err(why) => return Response::Notification(Delivery::Invalid(why)),
        };
        if let Err(retry_after_s) = lock(&self.notification_limits).admit(from, Instant::now()) {
            return Response::Notification(Delivery::Later { retry_after_s });
        }
        let kind = note.kind;
        let id = Uuid::new_v4();
        let item = Received {
            id,
            from,
            name: peer.name.clone(),
            at_ms: now_ms(),
            note,
        };
        self.ui.update(|s| {
            let inbox = Arc::make_mut(&mut s.notifications);
            inbox.insert(0, item);
            inbox.truncate(50);
        });
        drop(peers);
        if kind == Kind::Urgent {
            self.ui.attention_if_away();
        }
        if settings.sounds != Sounds::Muted {
            self.speaker
                .notification(settings.notifications.sound, kind);
        }
        Response::Notification(Delivery::Received(id))
    }
}

/// A rolling minute on a monotonic clock. Dismissing a message doesn't
/// replenish a sender's allowance. No entry lives beyond the session.
#[derive(Default)]
pub(super) struct Limits(VecDeque<(InstanceId, Instant)>);

impl Limits {
    pub(super) fn admit(&mut self, peer: InstanceId, now: Instant) -> Result<(), u64> {
        let age = |t| now.duration_since(t).as_secs();
        while self.0.front().is_some_and(|&(_, t)| age(t) >= 60) {
            self.0.pop_front();
        }
        let mut own = self.0.iter().filter(|(id, _)| *id == peer);
        if let Some((_, first)) = own.next()
            && own.count() >= 9
        {
            return Err(60 - age(*first));
        }
        if self.0.len() >= 50 {
            return Err(60 - age(self.0[0].1));
        }
        self.0.push_back((peer, now));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notification_in_help_can_be_sent() {
        let text = include_str!("../control/help.md");
        let line = text
            .lines()
            .find(|l| l.trim_start().starts_with('{') && l.contains("\"subject\""))
            .unwrap();
        let body: Body = serde_json::from_str(line).unwrap();
        assert_eq!(body.kind, Kind::Success);
        assert_eq!(body.computer.as_deref(), Some("Desktop Swift Heron"));
        Notification {
            kind: body.kind,
            subject: body.subject,
            message: body.message,
        }
        .checked()
        .unwrap();
    }

    #[test]
    fn limits_each_sender_and_the_whole_inbox_over_a_rolling_minute() {
        let mut limits = Limits::default();
        let start = Instant::now();
        for _ in 0..5 {
            let peer = Uuid::new_v4();
            for _ in 0..10 {
                limits.admit(peer, start).unwrap();
            }
            assert_eq!(limits.admit(peer, start + Duration::from_secs(9)), Err(51));
        }
        let peer = Uuid::new_v4();
        assert_eq!(limits.admit(peer, start + Duration::from_secs(59)), Err(1));
        limits.admit(peer, start + Duration::from_secs(60)).unwrap();
    }
}
