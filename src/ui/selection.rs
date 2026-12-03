//! Several projects ticked in the list, to push, pull or sync together.

use super::remote_projects::remote_only;
use crate::core::{UiState, name_list};
use crate::model::{Project, ProjectId, TransferKind};
use std::collections::HashSet;

/// What is ticked while the list shows boxes to tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub ticked: HashSet<ProjectId>,
    /// The last one clicked, where a Shift-click's range starts.
    pub anchor: Option<ProjectId>,
}

impl Selection {
    /// A plain click on a box: ticks `id`, or unticks it.
    pub fn toggle(&mut self, id: ProjectId) {
        if !self.ticked.remove(&id) {
            self.ticked.insert(id);
        }
        self.anchor = Some(id);
    }

    /// A Shift-click: ticks every project listed from the last one clicked
    /// to `id`. The start stays, as in a file manager.
    pub fn extend(&mut self, listed: &[ProjectId], id: ProjectId) {
        let at = |x: ProjectId| listed.iter().position(|l| *l == x);
        match (self.anchor.and_then(at), at(id)) {
            (Some(a), Some(b)) => self.ticked.extend(&listed[a.min(b)..=a.max(b)]),
            _ => {
                self.ticked.insert(id);
                self.anchor = Some(id);
            }
        }
    }

    /// The ticked projects the list still shows, in its order.
    pub fn in_order(&self, listed: &[ProjectId]) -> Vec<ProjectId> {
        listed
            .iter()
            .copied()
            .filter(|id| self.ticked.contains(id))
            .collect()
    }
}

/// Every project the list shows, in its order: this computer's, as
/// `shown` sorts them, then those only on the selected computer while it
/// answers.
pub fn listed(s: &UiState, shown: &[&Project]) -> Vec<ProjectId> {
    let mut ids: Vec<ProjectId> = shown.iter().map(|p| p.id).collect();
    let online = s
        .selected_peer
        .and_then(|id| s.peer(id))
        .is_some_and(|p| p.online);
    if online {
        ids.extend(remote_only(s).into_iter().map(|(id, _)| id));
    }
    ids
}

/// A project's name here, or on the selected computer for one only there.
pub fn name_of(s: &UiState, id: ProjectId) -> String {
    s.project(id)
        .map(|p| p.name.clone())
        .or_else(|| s.remote_projects.get(&id).map(|p| p.name.clone()))
        .unwrap_or_default()
}

/// Which of `chosen` the button for `kind` transfers: a push needs a
/// folder here, a pull the project on the other computer, and a sync
/// either. Returns those it takes and those it leaves out.
pub fn for_kind(
    s: &UiState,
    chosen: &[ProjectId],
    kind: TransferKind,
) -> (Vec<ProjectId>, Vec<ProjectId>) {
    chosen.iter().partition(|&&id| match kind {
        TransferKind::Push => s
            .project(id)
            .is_some_and(|p| p.folders.iter().any(|f| f.local_path.is_some())),
        TransferKind::Pull => s.remote_projects.contains_key(&id),
        TransferKind::Sync => true,
    })
}

/// Under a button: why it can't start with what is ticked, or which ticked
/// projects it leaves out. (blocked, note)
pub fn kind_words(
    s: &UiState,
    chosen: &[ProjectId],
    kind: TransferKind,
    peer: &str,
) -> (Option<String>, Option<String>) {
    if chosen.is_empty() {
        return (Some("Tick a project first.".into()), None);
    }
    let (taken, left) = for_kind(s, chosen, kind);
    let names: Vec<String> = left.iter().map(|&id| name_of(s, id)).collect();
    let one = chosen.len() == 1;
    match kind {
        TransferKind::Push if taken.is_empty() => (
            Some(match one {
                true => "It has no folder on this computer yet.".into(),
                false => "None of these projects have a folder on this computer yet.".into(),
            }),
            None,
        ),
        TransferKind::Pull if taken.is_empty() => (
            Some(match one {
                true => format!("It isn't on {peer}."),
                false => format!("None of these projects are on {peer}."),
            }),
            None,
        ),
        _ if names.is_empty() => (None, None),
        TransferKind::Push => (
            None,
            Some(format!(
                "Leaves out {}, with no folder on this computer.",
                name_list(&names)
            )),
        ),
        _ => (
            None,
            Some(format!(
                "Leaves out {}, which {} on {peer}.",
                name_list(&names),
                if names.len() == 1 { "isn't" } else { "aren't" }
            )),
        ),
    }
}

#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;
