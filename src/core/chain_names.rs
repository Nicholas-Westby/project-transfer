//! The computers that steps of chains are with (`chain::BuiltIn`), by the
//! names they have now. A chain says such a name wherever it is read, also
//! once the two computers are no longer paired, so it is kept with the step.

use super::Core;
use crate::chain::{called, calls};
use crate::model::Peer;
use crate::transfer::commands::update_commands;
use tracing::warn;

impl Core {
    /// Has the chains call `peers` by their names.
    pub(super) async fn name_in_chains(&self, peers: &[Peer]) {
        let news = {
            let all = self.shared.projects.read().await;
            let library = self.shared.shared_commands.read().await;
            peers.iter().any(|p| !calls(&all, &library, p.id, &p.name))
        };
        if !news {
            return;
        }
        let named = update_commands(&self.shared, |all, library| {
            for p in peers {
                called(all, library, p.id, &p.name);
            }
            Ok(())
        });
        match named.await {
            Ok(()) => self.sync_projects().await,
            Err(e) => warn!("could not save a computer's new name in the chains: {e:#}"),
        }
    }
}
