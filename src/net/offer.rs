//! What a computer ticked for a project's Pull files
//! (`remote_commands::PULL_FILES`) is answered when the permissions it was
//! given would turn it away: the reads a pull of that one project takes,
//! and the note that the pull ended. Nothing that writes a file, changes a
//! project or reads another one.

use super::Shared;
use crate::model::{Peer, ProjectId};
use crate::protocol::Request;
use crate::remote_commands;

/// The project `req` reads for a pull, if that is all it does.
/// `CountFiles` is not among them: only a push preview asks it, of the
/// computer whose files a push would remove.
fn read_for_a_pull(req: &Request) -> Option<ProjectId> {
    use Request as R;
    match req {
        R::ProjectInfo { project }
        | R::Manifest { project, .. }
        | R::Hashes { project, .. }
        | R::GetFile { project, .. }
        | R::ReadFile { project, .. }
        | R::EndPull { project, .. } => Some(*project),
        _ => None,
    }
}

/// Whether `peer` is answered `req` for being ticked. Asked again for
/// every request, so unticking it, deleting the command or unpairing
/// ends a pull that is under way.
pub(super) async fn covers(shared: &Shared, req: &Request, peer: Option<&Peer>) -> bool {
    let (Some(peer), Some(project)) = (peer, read_for_a_pull(req)) else {
        return false;
    };
    remote_commands::may_pull(&shared.projects.read().await, project, peer.id)
}
