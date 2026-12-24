//! One command as the project's list, the compact view and Organize know
//! it: kept here, or on another computer that lets this one run it.

use crate::core::{CommandRun, PeerView, UiState};
use crate::model::Command;
use crate::model::groups::Row;
use crate::protocol::RemoteCommand;
use crate::ui::between;

#[derive(Clone, Copy)]
pub(in crate::ui) enum Item<'a> {
    Here(&'a Command),
    There(&'a PeerView, &'a RemoteCommand),
}

impl<'a> Item<'a> {
    pub(in crate::ui) fn run(self, s: &UiState) -> Option<&CommandRun> {
        match self {
            Self::Here(c) => s.command_runs.get(&c.id),
            Self::There(peer, c) => s.remote_runs.get(&(peer.peer.id, c.project, c.id)),
        }
    }

    pub(super) fn label(self) -> &'a str {
        match self {
            Self::Here(c) => &c.label,
            Self::There(_, c) => &c.label,
        }
    }

    /// The computer that keeps it, unless that is this one.
    fn away(self) -> Option<String> {
        match self {
            Self::Here(_) => None,
            Self::There(peer, _) => Some(peer.peer.name.clone()),
        }
    }

    /// Short, for what sorts it or moves it.
    pub(super) fn name(self) -> String {
        joined(self.label(), self.away())
    }

    /// Which computers it goes between, for one the app has built in.
    pub(in crate::ui) fn ends(self, s: &UiState) -> Option<String> {
        match self {
            Self::Here(c) => between::here(s, c),
            Self::There(peer, c) => between::there(peer, c),
        }
    }

    /// What tells it from others of its name: the computers it goes
    /// between, or else the one that runs it.
    pub(in crate::ui) fn apart(self, s: &UiState) -> Option<String> {
        self.ends(s).or_else(|| self.away())
    }

    /// All it shows, for a search.
    pub(super) fn shown(self, s: &UiState) -> String {
        joined(self.label(), self.apart(s))
    }

    pub(in crate::ui) fn key(self) -> Row {
        match self {
            Self::Here(c) => Row::Here(c.id),
            Self::There(peer, c) => Row::There(peer.peer.id, c.id),
        }
    }
}

fn joined(name: &str, apart: Option<String>) -> String {
    match apart {
        Some(apart) => format!("{name} · {apart}"),
        None => name.into(),
    }
}
