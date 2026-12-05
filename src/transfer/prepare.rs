//! Building the preview: scan both sides, compare, hash only what is unclear.

use super::baseline::KeptBy;
use super::preview::{Preview, TransferRequest};
use super::projects::{check_names_for, default_path};
use super::scans::{Ask, Ctx, Scans, Sides};
use super::{home, link};
use crate::ignore_rules::{IgnoreSpec, Matcher};
use crate::model::{Direction, FolderId, Os, Project, ProjectId};
use crate::net::{Connection, Shared, lost, on_peer};
use crate::protocol::{ProjectSummary, Request, Response};
use anyhow::{Context, anyhow};

/// Fails unless `conn` reaches the computer the request names.
pub(super) fn check_peer(conn: &Connection, req: &TransferRequest) -> anyhow::Result<()> {
    if conn.peer_id() != req.peer {
        return Err(lost(anyhow!(
            "This connection goes to {}, which is not the computer you chose. Try again.",
            conn.peer_name()
        )));
    }
    Ok(())
}

pub(super) async fn local_project(shared: &Shared, id: ProjectId) -> Option<Project> {
    shared
        .projects
        .read()
        .await
        .iter()
        .find(|p| p.id == id)
        .cloned()
}

pub(super) fn unexpected(conn: &Connection, what: &str, r: Response) -> anyhow::Error {
    match r {
        Response::Refused { reason } => on_peer(reason),
        other => on_peer(format!(
            "{} answered {what} with {other:?}",
            conn.peer_name()
        )),
    }
}

/// Asks first, so a missing permission stops the preview with a clear reason.
/// Returns the other computer's projects.
async fn check_allowed(
    conn: &mut Connection,
    direction: Direction,
) -> anyhow::Result<Vec<ProjectSummary>> {
    let name = conn.peer_name().to_string();
    let (allows, projects) = match conn.request(&Request::Status).await? {
        Response::Status {
            allows, projects, ..
        } => (allows, projects),
        other => return Err(unexpected(conn, "the status request", other)),
    };
    match direction {
        Direction::Push if !allows.may_push_to_me => Err(on_peer(format!(
            "{name} doesn't let this computer push to it. Allow pushing for it on {name}, then try again."
        ))),
        Direction::Pull if !allows.may_pull_from_me => Err(on_peer(format!(
            "{name} doesn't let this computer pull from it. Allow pulling for it on {name}, then try again."
        ))),
        _ => Ok(projects),
    }
}

pub async fn prepare(
    conn: &mut Connection,
    shared: &Shared,
    req: TransferRequest,
) -> anyhow::Result<Preview> {
    prepare_with(conn, shared, req, Scans::default()).await
}

/// `prepare`, using what `scans` holds before reading anything again. The
/// scans must have been made over `conn`, which the other computer's
/// answers about folders it has not set up depend on.
pub(super) async fn prepare_with(
    conn: &mut Connection,
    shared: &Shared,
    mut req: TransferRequest,
    scans: Scans,
) -> anyhow::Result<Preview> {
    check_peer(conn, &req)?;
    let theirs = check_allowed(conn, req.direction).await?;
    let peer = conn.peer_name().to_string();
    // The preview works on the projects as they will be once a match with
    // the other computer's project is saved, which only running it does.
    let mut projects = shared.projects.read().await.clone();
    let mut warnings = Vec::new();
    let link = link::plan(conn, &projects, req.project, &theirs).await?;
    if let Some(l) = &link {
        link::rekey(&mut projects, l.from, l.to, &l.folders).map_err(|e| anyhow::anyhow!(e))?;
        req.project = l.to;
        warnings.push(l.warning(&peer));
    }
    let settings = shared.settings.read().await.clone();
    let mut spec = IgnoreSpec::from_settings(&settings);
    spec.send_everything = req.send_everything;
    Matcher::new(&spec)?;
    let local = projects.iter().find(|p| p.id == req.project).cloned();
    let mut ctx = Ctx {
        conn,
        spec,
        project: req.project,
        warnings,
        left_out: Vec::new(),
        scans,
        want_baseline: false,
        check: false,
    };
    let mut folders = Vec::new();
    let description;
    match req.direction {
        Direction::Push => {
            let p = local.context("This project is not on this computer.")?;
            let ask = Request::ProjectInfo {
                project: req.project,
            };
            let info = match ctx.conn.request(&ask).await? {
                Response::ProjectInfo(info) => info,
                other => return Err(unexpected(ctx.conn, "the project request", other)),
            };
            let with_you = info.as_ref().is_some_and(|i| i.last_with_you);
            let kept_by = KeptBy::find(shared, Some(&p), req.peer, with_you).await;
            ctx.want_baseline = matches!(kept_by, KeptBy::There);
            description = p
                .description
                .replaces(&info.map(|i| i.description).unwrap_or_default());
            let multi = p.folders.len() > 1;
            let home = shared.home.as_deref();
            for f in &p.folders {
                let Some(root) = f.local_path.clone().filter(|r| r.is_dir()) else {
                    ctx.leave_out(
                        &f.name,
                        format!(
                            "It is not on this computer, and pushing it would empty the copy \
                             on {peer}."
                        ),
                    );
                    continue;
                };
                let hint = home.and_then(|h| home::home_hint(&root, &settings.projects_folder, h));
                let ask = Ask {
                    folder: f.id,
                    folder_name: &f.name,
                    project_name: &p.name,
                    multi,
                    hint,
                };
                let remote = ctx.remote_scan(ask).await?;
                let names: Vec<&str> = p.folders.iter().map(|f| f.name.as_str()).collect();
                check_names_for(&names, remote.os, &peer)?;
                if !remote.set_up && remote.exists && !remote.manifest.entries.is_empty() {
                    ctx.warnings.push(unclaimed(&remote.path, &peer));
                }
                let mine = ctx.local_scan(root.clone(), remote.os).await?;
                let side = Sides {
                    before: kept_by.folder(f.id, &remote),
                    folder: f.id,
                    name: f.name.clone(),
                    src: (mine, root.display().to_string()),
                    dst: (remote.manifest, remote.path),
                    local_root: root,
                    local_is_src: true,
                    dest_exists: remote.exists,
                    src_os: Os::current(),
                    dest_os: remote.os,
                };
                folders.push(ctx.plan(side).await?);
            }
        }
        Direction::Pull => {
            let info = match ctx
                .conn
                .request(&Request::ProjectInfo {
                    project: req.project,
                })
                .await?
            {
                Response::ProjectInfo(Some(info)) => info,
                Response::ProjectInfo(None) => {
                    return Err(on_peer(format!("{peer} does not have this project.")));
                }
                other => return Err(unexpected(ctx.conn, "the project request", other)),
            };
            let names: Vec<&str> = info.folders.iter().map(|f| f.name.as_str()).collect();
            check_names_for(&names, Os::current(), "This computer")?;
            let mine = local.as_ref().map(|p| p.description.clone());
            description = info.description.replaces(&mine.unwrap_or_default());
            let kept_by = KeptBy::find(shared, local.as_ref(), req.peer, info.last_with_you).await;
            ctx.want_baseline = matches!(kept_by, KeptBy::There);
            let multi = info.folders.len() > 1;
            for rf in &info.folders {
                let ask = Ask {
                    folder: rf.id,
                    folder_name: &rf.name,
                    project_name: &info.name,
                    multi,
                    hint: None,
                };
                let remote = ctx.remote_scan(ask).await?;
                if !remote.set_up || !remote.exists {
                    ctx.leave_out(
                        &rf.name,
                        format!("It is not on {peer}, and pulling it would empty the copy here."),
                    );
                    continue;
                }
                let known = local
                    .as_ref()
                    .and_then(|p| p.folders.iter().find(|f| f.id == rf.id));
                let dest = match known.and_then(|f| f.local_path.clone()) {
                    Some(p) => p,
                    None => match default_path(
                        &settings.projects_folder,
                        &projects,
                        req.project,
                        &info.name,
                        rf.id,
                        &rf.name,
                        multi,
                        rf.home_hint
                            .as_deref()
                            .and_then(|h| home::resolve(shared.home.as_deref(), h))
                            .as_deref(),
                    ) {
                        Ok(p) => p,
                        Err(reason) => {
                            ctx.leave_out(&rf.name, reason);
                            continue;
                        }
                    },
                };
                let mine = ctx.local_scan(dest.clone(), remote.os).await?;
                let set_up = known.is_some_and(|f| f.local_path.is_some());
                if !set_up && dest.is_dir() && !mine.entries.is_empty() {
                    ctx.warnings
                        .push(unclaimed(&dest.display().to_string(), &settings.name));
                }
                let side = Sides {
                    before: kept_by.folder(rf.id, &remote),
                    folder: rf.id,
                    name: known.map_or(rf.name.clone(), |f| f.name.clone()),
                    src: (remote.manifest, remote.path),
                    dst: (mine, dest.display().to_string()),
                    dest_exists: dest.is_dir(),
                    local_root: dest,
                    local_is_src: false,
                    src_os: remote.os,
                    dest_os: Os::current(),
                };
                folders.push(ctx.plan(side).await?);
            }
            // Folders only this computer has: pull never visits them, so say so
            // rather than leave them out without a word.
            let theirs: Vec<FolderId> = info.folders.iter().map(|f| f.id).collect();
            for f in local.iter().flat_map(|p| &p.folders) {
                if !theirs.contains(&f.id) {
                    ctx.leave_out(
                        &f.name,
                        format!(
                            "{peer} doesn't have this folder yet. Sync details with {peer} \
                             to add it there, then pull again."
                        ),
                    );
                }
            }
        }
    }
    Ok(Preview {
        request: req,
        folders,
        left_out: ctx.left_out,
        warnings: ctx.warnings,
        link,
        description,
        sync: None,
    })
}

/// A default path can be a folder that already exists and belongs to no
/// project; the mirror would remove what is there.
fn unclaimed(path: &str, computer: &str) -> String {
    format!(
        "`{path}` already exists on {computer} and isn't part of this project yet. Files there \
         that aren't in the source will be removed."
    )
}
