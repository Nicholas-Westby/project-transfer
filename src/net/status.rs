//! What a paired computer may learn about this one: its status, with the
//! paired computers this one can pass a connection along to (those it sees,
//! and those that park connections here), and its projects.

use super::Shared;
use crate::model::{InstanceId, Permissions, ProjectId, TakeProposals};
use crate::protocol::{ProjectSummary, Reachable, RemoteFolder, RemoteProject, Response};
use crate::remote_commands;
use crate::transfer::home::{home_hint, shown};

/// `reachable` leaves out the caller: it asked to reach the others.
pub(super) async fn status(shared: &Shared, allows: Permissions, caller: InstanceId) -> Response {
    let projects = shared
        .projects
        .read()
        .await
        .iter()
        .map(|p| ProjectSummary {
            id: p.id,
            name: p.name.clone(),
        })
        .collect();
    let seen: Vec<InstanceId> = shared.found.read().await.keys().copied().collect();
    let reachable = shared
        .peers
        .read()
        .await
        .iter()
        .filter(|p| p.id != caller)
        // Nothing can check that it is the one who answers.
        .filter(|p| !p.must_pair_again())
        .filter(|p| seen.contains(&p.id) || shared.parked.holds(p.id, &p.fingerprint))
        .map(|p| Reachable {
            id: p.id,
            name: p.name.clone(),
        })
        .collect();
    let offered = remote_commands::offered(&shared.projects.read().await, caller);
    let proposal_preferences = {
        let settings = shared.settings.read().await;
        match settings.proposals {
            TakeProposals::On => settings.proposal_preferences.clone(),
            TakeProposals::Off => String::new(),
        }
    };
    Response::Status {
        allows,
        projects,
        reachable,
        remote_commands: Some(offered),
        proposals: true,
        notifications: true,
        scratchpad: true,
        run_events: true,
        command_groups: true,
        scratchpad_files: true,
        scratchpad_replace: true,
        proposal_options: true,
        proposal_reasons: true,
        proposal_projects: true,
        proposal_preferences,
        pictures: true,
        continuous: true,
    }
}

/// `last_with_you` is about `caller`, the computer asking.
pub(super) async fn project_info(
    shared: &Shared,
    project: ProjectId,
    caller: InstanceId,
) -> Response {
    let pf = shared.settings.read().await.projects_folder.clone();
    let home = shared.home.as_deref();
    let projects = shared.projects.read().await;
    let info = projects
        .iter()
        .find(|p| p.id == project)
        .map(|p| RemoteProject {
            name: p.name.clone(),
            primary: p.primary,
            description: p.description.clone(),
            last_with_you: p.last_transfer.as_ref().is_some_and(|t| t.peer == caller),
            folders: p
                .folders
                .iter()
                .map(|f| RemoteFolder {
                    id: f.id,
                    name: f.name.clone(),
                    path: f.local_path.as_ref().map(|l| l.display().to_string()),
                    home_hint: f
                        .local_path
                        .as_deref()
                        .and_then(|l| home_hint(l, &pf, home?)),
                    shown: f.local_path.as_deref().map(|l| shown(l, home)),
                })
                .collect(),
        });
    Response::ProjectInfo(info)
}
