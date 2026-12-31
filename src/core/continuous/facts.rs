//! What a continuous push or pull goes by besides the files. Its user can
//! change any of it while it is on, so it is read anew each time.

use crate::core::Core;
use crate::ignore_rules::IgnoreSpec;
use crate::model::{CommandId, Direction, InstanceId, ProjectId};
use crate::remote_commands::{Continuous, Stops};
use std::path::PathBuf;

/// Which one it is. A command that works with another computer from now on
/// is another one.
#[derive(Clone, Copy)]
pub(super) struct What {
    pub(super) command: CommandId,
    pub(super) project: ProjectId,
    pub(super) peer: InstanceId,
    pub(super) direction: Direction,
}

#[derive(Clone)]
pub(super) struct Facts {
    /// The project's name, and the computer's.
    pub(super) project: String,
    pub(super) peer: String,
    pub(super) places: Vec<PathBuf>,
    pub(super) rules: IgnoreSpec,
    pub(super) stops: Stops,
}

impl Core {
    /// Fails, with the reason in a sentence, once it can't go on.
    pub(super) async fn facts(&self, w: &What) -> Result<Facts, String> {
        // First, as its command loses the computer that is unpaired.
        let peer = {
            let peers = self.shared.peers.read().await;
            let peer = peers.iter().find(|p| p.id == w.peer);
            peer.map(|p| p.name.clone())
        };
        let peer = peer.ok_or("The two computers are no longer paired.")?;
        let settings = self.shared.settings.read().await.clone();
        let projects = self.shared.projects.read().await;
        let p = projects.iter().find(|p| p.id == w.project);
        let p = p.ok_or("The project is no longer on this computer.")?;
        let c = p.commands.iter().find(|c| c.id == w.command && !c.deleted);
        let c = c.ok_or("The command was deleted.")?;
        let set = Continuous::of(c).ok_or("The command was deleted.")?;
        if set.with != Some(w.peer) {
            return Err("It works with another computer now. Run it again.".into());
        }
        Ok(Facts {
            project: p.name.clone(),
            peer,
            places: p
                .folders
                .iter()
                .filter_map(|f| f.local_path.clone())
                .collect(),
            rules: IgnoreSpec::for_project(&settings, p.id),
            stops: set.stops,
        })
    }
}
