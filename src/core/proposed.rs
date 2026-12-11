//! Proposed commands on this computer (`proposals`): those paired
//! computers made to its user, which wait in the window until decided, and
//! those its programs made to paired computers. Both are kept in
//! `proposals.json`, written before anyone hears of a change.

use super::{AppCore, Core};
use crate::model::{InstanceId, Sounds, TakeProposals};
use crate::proposals::{Book, Quiet, State, ended};
use crate::sound::Speaker;
use crate::transfer::projects::now_ms;
use anyhow::Context;
use std::path::Path;
use tokio::sync::{Mutex, Notify};
use tracing::warn;

pub(super) struct Desk {
    pub book: Mutex<Book>,
    /// The app's sounds, which only a copy with a window plays aloud.
    pub speaker: Speaker,
    /// Wakes the watch over the proposals this computer's programs sent.
    pub sent_one: Notify,
    /// How often the log says a proposal was turned away.
    pub quiet: std::sync::Mutex<Quiet>,
}

impl Desk {
    /// `window`: whether this copy of the app has one, and so is heard.
    pub fn open(root: &Path, window: bool) -> Desk {
        Desk {
            book: Mutex::new(Book::load(root)),
            speaker: match window {
                true => Speaker::real(),
                false => Speaker::silent(),
            },
            sent_one: Notify::new(),
            quiet: std::sync::Mutex::new(Quiet::default()),
        }
    }
}

impl Core {
    /// At start: forgets what no one needs any more, shows what waits,
    /// then keeps asking about what this computer's programs proposed.
    pub(super) async fn proposals_start(self) {
        {
            let mut book = self.proposals.book.lock().await;
            if book.forget_old(now_ms(), &self.paired_ids().await) {
                self.keep_or_log(&book);
            }
            self.show_proposals(&book);
        }
        self.watch_sent().await;
    }

    pub(super) async fn paired_ids(&self) -> Vec<InstanceId> {
        self.shared
            .peers
            .read()
            .await
            .iter()
            .map(|p| p.id)
            .collect()
    }

    /// Puts the proposals still waiting where the window draws them, and
    /// how each that waited before and no longer does ended.
    pub(super) fn show_proposals(&self, book: &Book) {
        let waiting: Vec<_> = book.waiting().cloned().collect();
        self.ui.update(|s| {
            ended::note(&mut s.proposals_ended, &s.proposals, book);
            s.proposals = waiting;
        });
    }

    pub(super) fn keep(&self, book: &Book) -> anyhow::Result<()> {
        let root = self.shared.store.root();
        book.save(root)
            .context("Could not save the proposed commands")
    }

    /// For a change whose loss costs no command: what the user decided
    /// stands, and an old state of it is what a restart shows.
    pub(super) fn keep_or_log(&self, book: &Book) {
        if let Err(e) = self.keep(book) {
            warn!("{e:#}");
        }
    }

    /// Unpairing takes back everything between the two computers, so
    /// what one proposed to the other is gone with it.
    pub(super) async fn forget_proposals_of(&self, computer: InstanceId) {
        let mut book = self.proposals.book.lock().await;
        let paired: Vec<InstanceId> = self.paired_ids().await;
        let others: Vec<InstanceId> = paired.into_iter().filter(|p| *p != computer).collect();
        if book.forget_old(now_ms(), &others) {
            self.keep_or_log(&book);
            self.show_proposals(&book);
        }
    }

    /// Turned off, proposals are turned away, those waiting too, and the
    /// computers that made them hear so, as a transfer under way stops
    /// when programs may no longer push and pull.
    pub(super) async fn set_take_proposals(&self, on: bool) -> anyhow::Result<()> {
        let choice = match on {
            true => TakeProposals::On,
            false => TakeProposals::Off,
        };
        self.update_settings(|s| s.proposals = choice).await?;
        let off = "Paired computers can no longer propose commands.";
        let said = match (on, self.turn_away_waiting(on).await) {
            (true, _) => "Paired computers can propose commands again. Each waits for you to \
                          accept or reject it."
                .to_string(),
            (false, 0) => off.to_string(),
            (false, 1) => format!(
                "{off} The proposal that waited was turned away, and the computer that made it \
                 hears so."
            ),
            (false, n) => format!(
                "{off} The {n} proposals that waited were turned away, and the computers that \
                 made them hear so."
            ),
        };
        self.ui.info(said);
        Ok(())
    }

    /// Unless `on`, turns away every proposal still waiting: how many.
    /// Under the lock a proposal is taken in by, after the setting is
    /// saved, so none slips in behind it.
    async fn turn_away_waiting(&self, on: bool) -> usize {
        if on {
            return 0;
        }
        let mut book = self.proposals.book.lock().await;
        let now = now_ms();
        let mut turned = 0;
        for r in book.received.iter_mut().filter(|r| r.waiting()) {
            for item in r.items.iter_mut().filter(|i| i.state.waiting()) {
                item.state = State::TurnedAway;
            }
            r.finish(now);
            turned += 1;
        }
        if turned > 0 {
            self.keep_or_log(&book);
            self.show_proposals(&book);
        }
        turned
    }

    /// Plays the chime that says commands were proposed, unless this
    /// computer's user muted the app's sounds. The window asks for it as a
    /// proposal comes while it runs.
    pub(super) async fn chime(&self) {
        if self.shared.settings.read().await.sounds == Sounds::Muted {
            return;
        }
        self.proposals.speaker.chime();
    }

    pub(super) async fn set_sounds(&self, on: bool) -> anyhow::Result<()> {
        let choice = match on {
            true => Sounds::On,
            false => Sounds::Muted,
        };
        self.update_settings(|s| s.sounds = choice).await?;
        self.ui.info(match on {
            true => "Project Transfer makes sounds again.",
            false => "Muted all sounds. Project Transfer makes none.",
        });
        Ok(())
    }
}

impl AppCore {
    /// How many sounds this copy played, or would have with a window.
    pub fn sounds_played(&self) -> usize {
        self.core.proposals.speaker.played()
    }
}
