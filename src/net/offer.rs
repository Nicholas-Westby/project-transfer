//! Project-scoped rights when a peer has no general transfer permission.
//! Rechecked on each request, including writes inside a push.

use super::{Shared, handlers::SessionState};
use crate::model::Peer;
use crate::protocol::Request;
use crate::remote_commands::{may_pull, may_push};

pub(super) async fn covers(
    shared: &Shared,
    state: &SessionState,
    req: &Request,
    peer: Option<&Peer>,
) -> bool {
    use Request as R;
    let Some(peer) = peer else { return false };
    let projects = shared.projects.read().await;
    let pulls = |id| may_pull(&projects, id, peer.id);
    let pushes = |id| may_push(&projects, id, peer.id);
    match req {
        R::ProjectInfo { project } | R::Manifest { project, .. } | R::Hashes { project, .. } => {
            pulls(*project) || pushes(*project)
        }
        R::GetFile { project, .. } | R::ReadFile { project, .. } | R::EndPull { project, .. } => {
            pulls(*project)
        }
        R::CountFiles { project, .. } => pushes(*project),
        R::BeginPush { project, .. } => pushes(project.id),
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
    may_push(projects, project, peer)
        && projects.iter().find(|p| p.id == project).is_some_and(|p| {
            p.folders
                .iter()
                .any(|f| f.id == folder && f.local_path.as_deref() == Some(path))
        })
}
