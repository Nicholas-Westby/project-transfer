//! A computer that has to be paired again (`Peer::must_pair_again`): what
//! the window says of it, and the ways to do it.

use super::{App, Sheet};
use crate::core::{NEW_KEYS, PeerView, UiState};
use crate::discovery::Discovered;
use crate::model::InstanceId;
use crate::protocol::PROTOCOL_VERSION;
use egui::Ui;

pub(super) const STATUS: &str = "Needs pairing again";
pub(super) const BUTTON: &str = "Pair again";

/// Computer `id`, if it is one to pair again.
pub(super) fn due(s: &UiState, id: InstanceId) -> Option<&PeerView> {
    s.peer(id).filter(|p| p.peer.must_pair_again())
}

/// Why `name` is, as a sentence.
pub(super) fn reason(name: &str) -> String {
    format!("{name} has to be paired again, because {NEW_KEYS}.")
}

/// The same, and what comes first: it has to know the new keys too.
pub(super) fn update_first(name: &str) -> String {
    format!("{} Update Project Transfer there first.", reason(name))
}

/// In the sheets that pair it, whose boxes are ticked as before.
pub(super) const AS_BEFORE: &str = "The boxes below start out as they were.";

/// Anyone can claim to be a computer that gets back what it was allowed.
pub(super) const BY_THE_CODE: &str = "Only the code shows that it is the same computer.";

/// Why nothing can be done with `p` just now: it is offline, with what to
/// do about that in `then`, or it has to be paired again.
pub(super) fn out_of_reach(p: &PeerView, then: &str) -> String {
    let name = &p.peer.name;
    match p.peer.must_pair_again() {
        true => format!("{name} has to be paired again first. Open the menu in the bar above."),
        false => format!("{name} is offline. {then}"),
    }
}

/// The sheet that pairs `p` again, where this computer sees it now or else
/// last reached it, with the boxes ticked as both computers had them.
pub(super) fn sheet(s: &UiState, p: &PeerView, listed: bool) -> Sheet {
    let p = &p.peer;
    let seen = s.discovered.iter().find(|d| d.id == p.id).cloned();
    Sheet::PairSetup {
        target: seen.unwrap_or_else(|| Discovered {
            id: p.id,
            name: p.name.clone(),
            addrs: p.last_address.into_iter().collect(),
            version: PROTOCOL_VERSION,
            via: p.via,
        }),
        requested: p.granted,
        offered: p.allows,
        listed,
    }
}

impl App {
    /// In the session bar, when the selected computer is one to pair again.
    pub(super) fn pair_again_link(&mut self, ui: &mut Ui, s: &UiState) {
        let Some(p) = s.selected_peer.and_then(|id| due(s, id)) else {
            return;
        };
        if self.bar_link(ui, s, BUTTON, reason(&p.peer.name)) {
            self.view.sheet = sheet(s, p, false);
        }
    }
}
