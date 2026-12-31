//! Project-scoped rights when a peer has no general transfer permission.
//! Rechecked on each request, including writes inside a push.

use super::{Shared, handlers::SessionState};
use crate::model::{Direction, Peer};
use crate::protocol::Request;
use crate::remote_commands::{self, PULL_FILES, PUSH_FILES};

pub(super) fn permitted(
    projects: &[crate::model::Project],
    state: &SessionState,
    id: crate::model::ProjectId,
    peer: crate::model::InstanceId,
    kind: &str,
) -> bool {
    grant(projects, state, id, peer, kind).is_some()
}

pub(super) fn grant(
    projects: &[crate::model::Project],
    state: &SessionState,
    id: crate::model::ProjectId,
    peer: crate::model::InstanceId,
    kind: &str,
) -> Option<crate::model::CommandId> {
    let p = projects.iter().find(|p| p.id == id)?;
    p.commands
        .iter()
        .find(|c| {
            remote_commands::builtin(c) == Some(kind)
                && remote_commands::allowed(projects, p, c, peer)
                && (!remote_commands::gated(c)
                    || state
                        .approved
                        .as_ref()
                        .is_some_and(|a| a.peer == peer && a.unchanged(p, c, None)))
        })
        .map(|c| c.id)
}

pub(super) async fn covers(
    shared: &Shared,
    state: &SessionState,
    req: &Request,
    peer: Option<&Peer>,
) -> bool {
    use Request as R;
    let Some(peer) = peer else { return false };
    let projects = shared.projects.read().await;
    let pulls = |id| permitted(&projects, state, id, peer.id, PULL_FILES);
    let pushes = |id| permitted(&projects, state, id, peer.id, PUSH_FILES);
    match req {
        // Listing an offered transfer needs the configured folder names
        // to show where it would write. No directory scan is permitted yet.
        R::ProjectInfo { project } => {
            remote_commands::may_pull(&projects, *project, peer.id)
                || remote_commands::may_push(&projects, *project, peer.id)
        }
        R::Manifest { project, .. } | R::Hashes { project, .. } => {
            pulls(*project) || pushes(*project)
        }
        R::GetFile { project, .. }
        | R::ReadFile { project, .. }
        | R::ReadStill { project, .. }
        | R::EndPull { project, .. } => pulls(*project),
        R::CountFiles { project, .. } => pushes(*project),
        R::BeginPush { project, .. } => pushes(project.id),
        // Goes on by itself, so an approval for one transfer won't do.
        R::Continuous {
            project, direction, ..
        } => {
            let kind = match direction {
                Direction::Push => PUSH_FILES,
                Direction::Pull => PULL_FILES,
            };
            let nothing = SessionState::default();
            permitted(&projects, &nothing, *project, peer.id, kind)
        }
        // The file handler checks the live grant and drains a refused body.
        // An ended push must release its claim even after the grant is gone.
        R::PutFile { .. } | R::EndPush => state.destination().is_some(),
        R::MakeDir { .. } | R::MakeSymlink { .. } | R::SetMtime { .. } | R::Remove { .. } => {
            writable(&projects, state, peer.id)
        }
        _ => false,
    }
}

pub(super) async fn can_write(
    shared: &Shared,
    state: &SessionState,
    peer: crate::model::InstanceId,
) -> bool {
    writable(&shared.projects.read().await, state, peer)
}

fn writable(
    projects: &[crate::model::Project],
    state: &SessionState,
    peer: crate::model::InstanceId,
) -> bool {
    let Some((project, folder, path)) = state.destination() else {
        return false;
    };
    permitted(projects, state, project, peer, PUSH_FILES)
        && projects.iter().find(|p| p.id == project).is_some_and(|p| {
            p.folders
                .iter()
                .any(|f| f.id == folder && f.local_path.as_deref() == Some(path))
        })
}
