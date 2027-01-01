//! A local, bounded record for programs following transfers. One guard per
//! execution (per pass for continuous transfers), including when a connection
//! or a task goes away before the usual end.
use crate::model::{Direction, InstanceId, ProjectId};
use crate::transfer::projects::now_ms;
use serde::Serialize;
use std::collections::VecDeque;
use std::time::Duration;
use tokio::sync::watch;
use uuid::Uuid;

const LIMIT: usize = 256;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Event {
    pub id: Uuid,
    pub transfer_id: Uuid,
    pub project_id: ProjectId,
    pub computer_id: InstanceId,
    pub direction: &'static str,
    pub flow: &'static str,
    pub by_peer: bool,
    pub continuous: bool,
    pub state: &'static str,
    pub at_ms: i64,
    #[serde(flatten)]
    pub counts: Option<Counts>,
}

/// What one did, as far as this computer knows: an older version tells of
/// its pull only how many files it brought.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Counts {
    pub files: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removed: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed: Option<u64>,
}

struct History {
    before: Uuid,
    entries: VecDeque<Event>,
}

#[derive(Clone)]
pub struct TransferEvents(watch::Sender<History>);

impl Default for TransferEvents {
    fn default() -> Self {
        let history = History {
            before: Uuid::new_v4(),
            entries: VecDeque::new(),
        };
        Self(watch::channel(history).0)
    }
}

pub(crate) struct Active {
    log: TransferEvents,
    event: Event,
}

impl Active {
    fn record(&mut self, state: &'static str) {
        self.event.id = Uuid::new_v4();
        self.event.at_ms = now_ms();
        self.event.state = state;
        self.log.0.send_modify(|h| {
            if h.entries.len() == LIMIT {
                h.before = h.entries.pop_front().unwrap().id;
            }
            h.entries.push_back(self.event.clone());
        });
    }

    /// What it did by now, which one that breaks off tells of too.
    pub(crate) fn so_far(&mut self, counts: Counts) {
        self.event.counts = Some(counts);
    }

    /// It ended, having done what it last said, if anything.
    pub(crate) fn end(mut self, state: &'static str) {
        self.record(state);
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        if self.event.state == "started" {
            self.record("interrupted");
        }
    }
}

impl TransferEvents {
    pub(crate) fn start(
        &self,
        project_id: ProjectId,
        computer_id: InstanceId,
        direction: Direction,
        by_peer: bool,
        continuous: bool,
    ) -> Active {
        let push = direction == Direction::Push;
        let event = Event {
            id: Uuid::nil(),
            transfer_id: Uuid::new_v4(),
            project_id,
            computer_id,
            direction: if push { "push" } else { "pull" },
            flow: if push == by_peer {
                "incoming"
            } else {
                "outgoing"
            },
            by_peer,
            continuous,
            state: "",
            at_ms: 0,
            counts: None,
        };
        let mut active = Active {
            log: self.clone(),
            event,
        };
        active.record("started");
        active
    }

    /// Subscribe before reading. A change between the read and the wait
    /// wakes every listener, including a second one at the same cursor.
    pub(crate) async fn read(
        &self,
        after: Option<Uuid>,
        wait: Duration,
        include: impl Fn(&Event) -> bool,
    ) -> (Uuid, bool, Vec<Event>) {
        let until = tokio::time::Instant::now() + wait;
        let mut rx = self.0.subscribe();
        let mut cursor = after;
        loop {
            {
                let h = rx.borrow_and_update();
                let last = h.entries.back().map_or(h.before, |e| e.id);
                let Some(id) = cursor else {
                    return (last, false, vec![]);
                };
                let start = if id == h.before {
                    0
                } else if let Some(i) = h.entries.iter().position(|e| e.id == id) {
                    i + 1
                } else {
                    return (last, true, vec![]);
                };
                let events: Vec<_> = h
                    .entries
                    .iter()
                    .skip(start)
                    .filter(|e| include(e))
                    .cloned()
                    .collect();
                if !events.is_empty() || tokio::time::Instant::now() >= until {
                    return (last, false, events);
                }
                cursor = Some(last);
            }
            if tokio::time::timeout_at(until, rx.changed()).await.is_err() {
                return (cursor.unwrap(), false, vec![]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn a_waiting_listener_skips_unrelated_transfers() {
        let log = TransferEvents::default();
        let (cursor, _, _) = log.read(None, Duration::ZERO, |_| true).await;
        let project = Uuid::new_v4();
        let read = log.read(Some(cursor), Duration::from_secs(2), |e| {
            e.project_id == project
        });
        let write = async {
            tokio::task::yield_now().await;
            drop(log.start(Uuid::nil(), Uuid::nil(), Direction::Push, false, false));
            tokio::task::yield_now().await;
            log.start(project, Uuid::nil(), Direction::Pull, false, false)
                .end("cancelled");
        };
        let ((_, missed, events), ()) = tokio::join!(read, write);
        assert!(!missed);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].project_id, project);
        assert_eq!(events[1].state, "cancelled");
    }

    /// A program that adds up what arrived would else be told nothing of it.
    #[tokio::test]
    async fn one_that_breaks_off_tells_what_it_did_by_then() {
        let log = TransferEvents::default();
        let (first, _, _) = log.read(None, Duration::ZERO, |_| true).await;
        let mut active = log.start(Uuid::nil(), Uuid::nil(), Direction::Push, true, false);
        for files in 1..=3 {
            active.so_far(Counts {
                files,
                removed: Some(1),
                failed: None,
            });
        }
        drop(active);
        let (_, _, events) = log.read(Some(first), Duration::ZERO, |_| true).await;
        let told: Vec<_> = events.iter().map(|e| json!(e)).collect();
        assert!(told[0].get("files").is_none(), "{told:?}");
        assert_eq!(told[1]["state"], "interrupted");
        assert_eq!(
            (&told[1]["files"], &told[1]["removed"]),
            (&json!(3), &json!(1))
        );
        assert!(told[1].get("failed").is_none(), "{told:?}");
    }

    #[tokio::test]
    async fn watches_do_not_consume_each_others_events_and_gaps_are_explicit() {
        let log = TransferEvents::default();
        let read = |after| log.read(after, Duration::ZERO, |_| true);
        let (first, _, _) = read(None).await;
        let run = || log.start(Uuid::nil(), Uuid::nil(), Direction::Push, true, true);
        drop(run());
        for _ in 0..2 {
            let (_, missed, events) = read(Some(first)).await;
            assert!(!missed);
            assert_eq!(events.len(), 2);
            assert_eq!(events[0].transfer_id, events[1].transfer_id);
            assert_eq!(events[0].flow, "incoming");
            assert_eq!(events[1].state, "interrupted");
        }
        for _ in 0..LIMIT / 2 {
            drop(run());
        }
        assert!(read(Some(first)).await.1);
    }
}
