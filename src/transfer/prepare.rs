//! Building the preview: scan both sides, compare, hash only what is unclear.

use super::places::{self, Placing};
use super::preview::{FolderPreview, Preview, TransferRequest};
use super::projects::check_names_for;
use super::records::Records;
use super::scans::{Ask, Ctx, Scans};
use super::sides::Sides;
use super::theirs::{Stage, status};
use super::{home, link};
use crate::ignore_rules::{IgnoreSpec, Matcher};
use crate::model::{Direction, FolderId, Os, Project, ProjectId};
use crate::net::{Connection, Shared, lost, on_peer};
use crate::protocol::{Request, Response};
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

pub async fn prepare(
    conn: &mut Connection,
    shared: &Shared,
    req: TransferRequest,
) -> anyhow::Result<Preview> {
    prepare_with(conn, shared, req, Scans::default(), true, |_| {}, async {}).await
}

/// `prepare`, using what `scans` holds before reading anything again. The
/// scans must have been made over `conn`, which the other computer's
/// answers about folders it has not set up depend on. Without `hinted`,
/// a folder new to this computer goes under the Projects folder, wherever
/// the other computer keeps it (`unattended::prepare_unseen`). `told` hears
/// whether someone there has to approve it. Once that is done, and before
/// either copy is read, `ready` is waited for.
pub(super) async fn prepare_with(
    conn: &mut Connection,
    shared: &Shared,
    mut req: TransferRequest,
    mut scans: Scans,
    hinted: bool,
    told: impl Fn(Stage),
    ready: impl Future<Output = ()>,
) -> anyhow::Result<Preview> {
    check_peer(conn, &req)?;
    let status = status(conn).await?;
    let peer = conn.peer_name().to_string();
    let mut warnings = Vec::new();
    // Under the id the other computer has for it, which a project matched
    // by name only takes on below: that computer answers by its own ids.
    let there = {
        let projects = shared.projects.read().await;
        let mine = projects.iter().find(|p| p.id == req.project);
        mine.and_then(|p| link::counterpart(&projects, p, &status.projects))
    };
    let there = there.unwrap_or(req.project);
    status.check(&peer, req.direction, there)?;
    // A pass goes only where nobody has to approve it.
    if scans.pass.is_none() {
        status
            .approve_files(conn, there, req.direction, &told)
            .await?;
    }
    ready.await;
    // The preview works on the projects as they will be once a match with
    // the other computer's project is saved, which only running it does.
    // Read only now, as either wait can have been long.
    let mut projects = shared.projects.read().await.clone();
    let files_only = status.files_only(there, req.direction);
    let theirs = status.projects;
    let local_id = req.project;
    let link = link::plan(conn, &projects, req.project, &theirs).await?;
    if let Some(l) = &link {
        link::rekey(&mut projects, l.from, l.to, &l.folders).map_err(|e| anyhow::anyhow!(e))?;
        req.project = l.to;
        warnings.push(l.warning(&peer));
    }
    let settings = shared.settings.read().await.clone();
    let (spec, matcher) = match scans.rules.take() {
        Some(rules) => rules,
        None => {
            let mut spec = IgnoreSpec::for_project(&settings, local_id);
            spec.send_everything = req.send_everything;
            let matcher = Matcher::new(&spec)?;
            (spec, matcher)
        }
    };
    let local = projects.iter().find(|p| p.id == req.project).cloned();
    let mut ctx = Ctx {
        history: &shared.store.recovery,
        conn,
        spec,
        matcher,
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
            let (scans, mine) = (&ctx.scans, Some(&p));
            let records = Records::after(scans, shared, mine, req.peer, with_you, !hinted).await;
            ctx.want_baseline = records.asks();
            description = !files_only
                && p.description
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
                if files_only && !remote.set_up {
                    ctx.leave_out(&f.name, format!("Push files needs a matching folder set up on {peer}. Choose one there first."));
                    continue;
                }
                let names: Vec<&str> = p.folders.iter().map(|f| f.name.as_str()).collect();
                check_names_for(&names, remote.os, &peer)?;
                let claims = !remote.set_up && remote.exists && !remote.manifest.entries.is_empty();
                if claims {
                    ctx.warnings
                        .push(unclaimed(&remote.path, &peer, req.only_chosen));
                }
                let mine = ctx
                    .local_scan(root.clone(), remote.os, remote.manifest.conditions.as_ref())
                    .await?;
                let [before, own] = records.of(f.id, &root, &remote);
                let side = Sides {
                    before,
                    own,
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
                let mut planned = ctx.plan(side).await?;
                planned.unclaimed = claims;
                planned.dest_set_up = remote.set_up;
                folders.push(planned);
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
            places::check_names(&info)?;
            let mine = local.as_ref().map(|p| p.description.clone());
            description = info.description.replaces(&mine.unwrap_or_default());
            let (scans, mine, with_you) = (&ctx.scans, local.as_ref(), info.last_with_you);
            let records = Records::after(scans, shared, mine, req.peer, with_you, !hinted).await;
            ctx.want_baseline = records.asks();
            let multi = info.folders.len() > 1;
            let placing = Placing {
                projects: &projects,
                project: req.project,
                info: &info,
                projects_folder: &settings.projects_folder,
                home: shared.home.as_deref().filter(|_| hinted),
                peer: &peer,
            };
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
                let placed = match placing.of(rf) {
                    Ok(placed) => placed,
                    Err(reason) => {
                        ctx.leave_out(&rf.name, reason);
                        continue;
                    }
                };
                let dest = placed.path;
                let mine = ctx
                    .local_scan(dest.clone(), remote.os, remote.manifest.conditions.as_ref())
                    .await?;
                let claims = placed.new && dest.is_dir() && !mine.entries.is_empty();
                if claims {
                    let at = dest.display().to_string();
                    ctx.warnings
                        .push(unclaimed(&at, &settings.name, req.only_chosen));
                }
                let [before, own] = records.of(rf.id, &dest, &remote);
                let side = Sides {
                    before,
                    own,
                    folder: rf.id,
                    name: placed.known.map_or(rf.name.clone(), |f| f.name.clone()),
                    src: (remote.manifest, remote.path),
                    dst: (mine, dest.display().to_string()),
                    dest_exists: dest.is_dir(),
                    local_root: dest,
                    local_is_src: false,
                    src_os: remote.os,
                    dest_os: Os::current(),
                };
                let mut planned = ctx.plan(side).await?;
                planned.unclaimed = claims;
                planned.dest_set_up = !placed.new;
                folders.push(planned);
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
    // A push carries the description with the start of each folder it
    // sends, so one with no folder to send can't carry it either.
    let description = description && !(req.direction == Direction::Push && folders.is_empty());
    if req.only_chosen {
        folders.iter_mut().for_each(FolderPreview::untick_all);
    }
    let only_chosen = req.only_chosen;
    // With nothing ticked, a push still needs a folder to begin for it.
    let carried = req.direction == Direction::Pull || folders.iter().any(FolderPreview::is_there);
    Ok(Preview {
        request: req,
        folders,
        left_out: ctx.left_out,
        warnings: ctx.warnings,
        link,
        description: description && !only_chosen,
        description_left: description && only_chosen && carried,
        sync: None,
        files_only,
        unseen: !hinted,
        in_place: false,
    })
}

/// A default path can be a folder that already exists and belongs to no
/// project; the mirror would remove what is there.
fn unclaimed(path: &str, computer: &str, only_chosen: bool) -> String {
    let then = match only_chosen {
        true => "It becomes the project's folder if you tick a file for it.",
        false => "Files there that aren't in the source will be removed.",
    };
    format!("`{path}` already exists on {computer} and isn't part of this project yet. {then}")
}
