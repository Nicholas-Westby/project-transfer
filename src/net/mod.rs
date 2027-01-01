//! Encrypted connections between instances, pairing, and the permission gate.

use crate::identity::Identity;
use crate::model::{
    InstanceId, InstanceSettings, Peer, Permissions, Project, ProjectId, SharedCommand,
};
use crate::store::Store;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::RwLock;

mod call_back;
mod client;
mod continuous;
mod fault;
mod gate;
mod handlers;
mod handshake;
mod note_files;
mod offer;
mod older;
mod pair_client;
mod pair_deadline;
mod pair_server;
mod park;
mod parker;
mod peek;
mod relay;
mod remote_call;
mod routes;
mod run_events;
pub(crate) mod transfer_events;
pub use transfer_events::TransferEvents;
mod too_soon;
pub use run_events::{Completion, RunEvents};
mod server;
mod status;
mod tls;
mod writers;

#[cfg(test)]
mod hello_tests;
#[cfg(test)]
mod offer_tests;
#[cfg(test)]
pub(crate) mod older_support;
#[cfg(test)]
mod pair_again_tests;
#[cfg(test)]
mod pair_wait_tests;
#[cfg(test)]
mod park_tests;
#[cfg(test)]
mod parked_tests;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod through_tests;

pub use client::{Connection, NotThePairedComputer};
pub use continuous::{
    Brought, FromOthers, OnHere, Over, PassHere, Paths, Timing as ContinuousTiming,
};
pub use fault::{Disconnected, NotAllowed, OnPeer, Place, lost, on_peer};
pub use gate::{NotApproved, Refusal, UNPAIRED, may_ask, refused, why_not};
pub use handlers::note_files::NoteFiles;
pub use handlers::proposals::{Ask, Asked};
pub use handlers::remote_run::{RemoteRun, RemoteRunRequest, RunFilesRequest};
pub use older::OlderVersion;
pub use pair_client::{CANCELLED, PairStarted, pair_finish, pair_start};
pub use pair_deadline::{Deadline, OTHER_WAIT, PAIR_WAIT};
pub use pair_server::PairSlot;
pub use park::Parking;
pub use parker::Parker;
pub use peek::{At, FilePart, PartError, StillPart};
pub use remote_call::{Printed, RunEnd, RunEvent};
pub use server::serve;
pub use too_soon::TooSoon;
pub use writers::{Busy, Way, Writer, Writers, Writing};

/// What the server needs, shared with the app core.
#[derive(Clone)]
pub struct Shared {
    pub settings: Arc<RwLock<InstanceSettings>>,
    pub peers: Arc<RwLock<Vec<Peer>>>,
    pub projects: Arc<RwLock<Vec<Project>>>,
    /// Locked after `projects` whenever both are, so two edits never wait
    /// on each other.
    pub shared_commands: Arc<RwLock<Vec<SharedCommand>>>,
    /// Never sent anywhere. A lock that nobody waits in with it, so that a
    /// run can read them as it starts.
    pub secrets: Arc<std::sync::Mutex<Vec<crate::secrets::Secret>>>,
    pub store: Arc<Store>,
    pub identity: Arc<Identity>,
    pub events: tokio::sync::mpsc::UnboundedSender<NetEvent>,
    /// Where this computer sees other instances right now, from discovery,
    /// Add by address and the host search; empty for a computer seen only
    /// through a connection it parks here. Passing a connection along tries
    /// these first.
    /// Anyone on the network can announce any address, so the relay checks
    /// who answers before using one. Never holds a computer learned of
    /// through a relay, or this computer would offer to pass connections to
    /// one it can't reach itself.
    pub found: Arc<RwLock<HashMap<InstanceId, Vec<SocketAddr>>>>,
    /// Connections computers behind NAT keep open here, so that this one
    /// can call them back (`park`).
    pub parked: Parking,
    /// At most one pairing prompt waits for the user, whether the call came
    /// in directly or through a connection parked on another computer.
    pub pair_slot: PairSlot,
    /// This user's home folder, where folders from another computer's home
    /// land (see `transfer::home`). Tests give each instance its own.
    pub home: Option<std::path::PathBuf>,
    /// The transfers writing into this computer's projects just now.
    pub writers: Writers,
    pub run_events: RunEvents,
    pub transfer_events: TransferEvents,
    /// Session timers for scripts, chains and explicit project checks.
    pub starts: Arc<crate::core::Starts>,
    /// The continuous pushes and pulls that others have on with this one.
    pub continuous: FromOthers,
}

#[derive(Debug)]
pub enum NetEvent {
    PairPrompt {
        from_id: InstanceId,
        from_name: String,
        code: String,
        requested: Permissions,
        offered: Permissions,
        /// None declines.
        reply: tokio::sync::oneshot::Sender<Option<Permissions>>,
        /// Notified to withdraw after accepting, while the other side has
        /// not confirmed yet.
        cancel: std::sync::Arc<tokio::sync::Notify>,
        /// When the request goes unanswered; "More time" moves it on.
        deadline: Deadline,
    },
    /// A pairing another computer started ended without pairing.
    PairEnded {
        from_id: InstanceId,
        reason: String,
    },
    /// `asked_here` where it was this computer that asked. Each of the two
    /// can have asked the other one.
    Paired {
        peer: Peer,
        asked_here: bool,
    },
    Refused {
        peer_name: String,
        reason: String,
    },
    UsedGrant {
        project: ProjectId,
        command: crate::model::CommandId,
        peer: InstanceId,
        outcome: crate::core::Outcome,
        /// How long this computer had a part in it. None for a pull that
        /// read no file.
        took: Option<std::time::Duration>,
    },
    Received {
        project: ProjectId,
        peer: InstanceId,
        files: u64,
        /// Folders it made, which are none of those.
        folders: u64,
        /// Files and folders it removed, a folder as one. Of a pass the files
        /// in it.
        removed: u64,
        /// Files it replaced or removed that the recovery history has.
        kept: u64,
        /// Entries this computer refused; the log says why for each.
        failed: u64,
        /// Set for a pass of a continuous push.
        pass: Option<PassHere>,
    },
    /// A paired computer pulled `project` from this one.
    Sent {
        project: ProjectId,
        files: u64,
        /// Set for a pass of a continuous pull.
        pass: Option<PassHere>,
    },
    /// A paired computer's continuous push or pull is on with this one.
    ContinuousBegan(OnHere),
    /// With what a pass brought that broke off.
    ContinuousEnded(OnHere, Over, Brought),
    Log(String),
    /// A paired computer changed this computer's projects; the text says
    /// what, for the activity strip.
    ProjectsChanged(String),
    /// A computer behind NAT keeps a connection open here (`park`), so this
    /// one can call it back. Sent each time it parks one.
    Parked {
        id: InstanceId,
        name: String,
    },
    /// It has kept none here for a while.
    Unparked(InstanceId),
    /// A paired computer asks to run a command this one keeps.
    RunRemote(RemoteRunRequest),
    /// It has files to send with the run first.
    RunFiles(RunFilesRequest),
    ApproveFiles(
        Arc<crate::core::Approval>,
        tokio::sync::oneshot::Sender<Result<(), String>>,
    ),
    /// It proposes commands, or asks about a proposal it made.
    Proposal(Asked),
    Scratchpad {
        peer: InstanceId,
        fingerprint: String,
        note: crate::scratchpad::Note,
        reply: tokio::sync::oneshot::Sender<crate::protocol::Response>,
    },
    ScratchpadFiles(crate::net::NoteFiles),
    Notification {
        peer: InstanceId,
        fingerprint: String,
        note: crate::notifications::Notification,
        reply: tokio::sync::oneshot::Sender<crate::protocol::Response>,
    },
}

/// Adds or replaces the peer by id, saving before the in-memory list changes
/// so memory never claims a pairing the disk does not have.
async fn remember(shared: &Shared, peer: Peer) -> anyhow::Result<()> {
    let mut peers = shared.peers.write().await;
    // An incoming and an outgoing pairing can both have seen the old
    // keys at hello. Only the first may replace them with different ones.
    if keys_conflict(&peers, peer.id, &peer.fingerprint) {
        anyhow::bail!("{}: {}", peer.name, gate::IDENTITY_CHANGED_THERE);
    }
    let mut next: Vec<Peer> = peers.iter().filter(|p| p.id != peer.id).cloned().collect();
    next.push(peer);
    shared.store.save_peers(&next)?;
    *peers = next;
    Ok(())
}

/// Changes one paired peer under the write lock, so a permission change made
/// meanwhile is never overwritten with an old copy.
async fn update_peer(
    shared: &Shared,
    id: InstanceId,
    fingerprint: &str,
    change: impl FnOnce(&mut Peer),
) -> anyhow::Result<()> {
    let mut peers = shared.peers.write().await;
    let mut next = peers.clone();
    let Some(p) = next
        .iter_mut()
        .find(|p| p.id == id && p.fingerprint == fingerprint)
    else {
        return Ok(());
    };
    change(p);
    shared.store.save_peers(&next)?;
    *peers = next;
    Ok(())
}

/// Whether `id` is paired here with other keys than the ones `fingerprint`
/// is of: someone else uses that id, or that computer was set up again. One
/// that has to pair again anyway passes for a stranger, so that it can.
async fn other_keys(shared: &Shared, id: InstanceId, fingerprint: &str) -> bool {
    let peers = shared.peers.read().await;
    keys_conflict(&peers, id, fingerprint)
}

fn keys_conflict(peers: &[Peer], id: InstanceId, fingerprint: &str) -> bool {
    let other = |p: &Peer| p.id == id && p.fingerprint != fingerprint && !p.must_pair_again();
    peers.iter().any(other)
}

/// The paired peer with both this id and these keys.
async fn stored_peer(shared: &Shared, id: InstanceId, fingerprint: &str) -> Option<Peer> {
    shared
        .peers
        .read()
        .await
        .iter()
        .find(|p| p.id == id && p.fingerprint == fingerprint)
        .cloned()
}
