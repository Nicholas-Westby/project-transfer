//! The receiving side of a push.

use super::{Ctx, GrantUse, SessionState, refused};
use crate::logging::one_line;
use crate::model::{Direction, FolderId, Project, ProjectId};
use crate::net::{NetEvent, Writing};
use crate::protocol::{Request, Response};
use crate::remote_commands::PUSH_FILES;
use crate::transfer::home::resolve_all;
use crate::transfer::projects::{StartedBy, adopt, record_transfer, update_projects};
use crate::transfer::{Applier, Op, clear_leftovers, validate_name, validate_rel};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;
use tracing::{info, warn};

pub(super) const NO_PUSH: &str = "No push is in progress on this connection. Start the push again.";
/// The computer that pushed began another push of the project, which took
/// this one's place; this one's connection outlived it a moment.
pub(super) const TAKEN: &str =
    "A newer push of this project from the same computer took this one's place.";

pub struct PushState {
    pub(super) project: ProjectId,
    pub(super) folder: FolderId,
    pub(super) applier: Applier,
    /// Holds the project from the push's first folder to its end, so that
    /// no pull here writes into it meanwhile.
    pub(super) writing: Writing,
    /// Files written in this push, across its folders.
    pub(super) files: u64,
    removed: u64,
    /// Folders made in it.
    folders: u64,
    /// Their content bytes, for the log.
    pub(super) bytes: u64,
    /// Entries refused in this push, across its folders.
    failed: u64,
    /// Since the first folder of this push began.
    started: Instant,
    /// None for a computer that may push whatever it likes.
    used: Option<GrantUse>,
}

/// Which folder a push begins with and where the preview said it lands.
struct Landing<'a> {
    folder: FolderId,
    expected_path: &'a str,
    hints: &'a HashMap<FolderId, PathBuf>,
    /// No other folder gets a place.
    only: bool,
}

pub struct Incoming<'a> {
    pub rel: &'a str,
    pub size: u64,
    pub mtime_ms: i64,
    pub exec: bool,
}

pub async fn handle(ctx: &Ctx<'_>, state: &mut SessionState, req: Request) -> Response {
    match req {
        Request::BeginPush {
            project,
            folder,
            expected_path,
            home_hints,
            only,
        } => {
            let hints = resolve_all(&home_hints, ctx.shared.home.as_deref());
            let landing = Landing {
                folder,
                expected_path: &expected_path,
                hints: &hints,
                only,
            };
            begin(ctx, state, project, landing).await
        }
        Request::EndPush => end(ctx, state).await,
        Request::MakeDir { rel } => apply(ctx, state, &rel, Op::MakeDir),
        Request::MakeSymlink { rel, target } => apply(ctx, state, &rel, Op::Symlink(&target)),
        Request::SetMtime { rel, mtime_ms } => apply(ctx, state, &rel, Op::SetMtime(mtime_ms)),
        Request::Remove { rel, is_dir } => apply(ctx, state, &rel, Op::Remove(is_dir)),
        other => refused(format!("Unexpected request {other:?}.")),
    }
}

fn apply(ctx: &Ctx<'_>, state: &mut SessionState, rel: &str, op: Op<'_>) -> Response {
    let folder = matches!(op, Op::MakeDir);
    let gone = matches!(op, Op::Remove(_));
    let done = match (validate_rel(rel), &mut state.push) {
        (Err(reason), _) => Err(reason),
        (Ok(()), None) => Err(NO_PUSH.to_string()),
        (Ok(()), Some(push)) if !push.writing.held() => Err(TAKEN.to_string()),
        (Ok(()), Some(push)) => {
            // What this push already brought, by another name: a folder that
            // is spelled anew comes under both of its names, and once the old
            // name of something goes, nothing is removed.
            let again = (folder || gone) && push.applier.wrote(rel);
            op.apply(&push.applier, rel)
                .map_err(|e| e.why)
                .inspect(|()| {
                    push.folders += u64::from(folder && !again);
                    push.removed += u64::from(gone && !again);
                })
        }
    };
    match done {
        Ok(()) => Response::Ok,
        Err(reason) => refuse(ctx, state, rel, reason),
    }
}

/// The computer that pushed lists a refusal only until its summary closes,
/// so each one is counted and logged here as well.
pub(super) fn refuse(
    ctx: &Ctx<'_>,
    state: &mut SessionState,
    rel: &str,
    reason: String,
) -> Response {
    let (peer, why) = (&ctx.peer.name, one_line(&reason));
    match &mut state.push {
        Some(push) => {
            push.failed += 1;
            let root = push.applier.root().display();
            warn!("could not apply {rel:?} from {peer} to {root}: {why}");
        }
        None => warn!("could not apply {rel:?} from {peer}: {why}"),
    }
    refused(reason)
}

async fn begin(
    ctx: &Ctx<'_>,
    state: &mut SessionState,
    project: Project,
    landing: Landing<'_>,
) -> Response {
    let setup = Instant::now();
    let Landing {
        folder,
        expected_path,
        hints,
        only,
    } = landing;
    // Folder names become folder names here; the project's name is a label.
    for f in &project.folders {
        if let Err(reason) = validate_name(&f.name) {
            return refused(reason);
        }
    }
    if !project.folders.iter().any(|f| f.id == folder) {
        return refused("The pushed folder is not part of the pushed project.");
    }
    let (pf, me) = {
        let s = ctx.shared.settings.read().await;
        (s.projects_folder.clone(), s.name.clone())
    };
    // A refusal from here on ends the push, so the claim and the counts go
    // with it; the computer that pushes stops at a refused folder.
    let kept = state.push.take().filter(|p| p.project == project.id);
    let (writing, counts) = match kept {
        Some(p) => (
            p.writing,
            Some((
                (p.files, p.folders, p.removed),
                p.bytes,
                p.failed,
                p.started,
                p.used,
            )),
        ),
        None => {
            let (by, name) = (&ctx.peer.name, &project.name);
            let claimed = ctx
                .shared
                .writers
                .claim_push(project.id, ctx.peer.id, by, name, &me);
            match claimed {
                Ok(writing) => (writing, None),
                Err(why) => {
                    info!("turned away {by}'s push: {why}");
                    return refused(why);
                }
            }
        }
    };
    let adopted = update_projects(ctx.shared, |all| {
        if ctx.by_offer {
            // Ignore the sender's paths and metadata. Recheck permission
            // inside the same lock as the destination.
            if !crate::remote_commands::may_push(all, project.id, ctx.peer.id) {
                return Err(
                    "Push files is no longer allowed. Ask the other computer's user.".into(),
                );
            }
            let root = all
                .iter()
                .find(|p| p.id == project.id)
                .and_then(|p| p.folders.iter().find(|f| f.id == folder))
                .and_then(|f| f.local_path.clone())
                .filter(|r| r.display().to_string() == expected_path)
                .ok_or_else(|| moved(&me))?;
            writing.reserve(&root).map_err(|e| e.to_string())?;
            return Ok(root);
        }
        if let Some(why) = super::folders::placed_here_only(all, &project, &me) {
            return Err(why);
        }
        let known = all.iter().find(|p| p.id == project.id);
        let known = known.into_iter().flat_map(|p| &p.folders);
        let placed: Vec<_> = known
            .filter(|f| f.local_path.is_some())
            .map(|f| f.id)
            .collect();
        adopt(all, &project, &pf, &HashMap::new(), Some(hints))?;
        let p = all
            .iter_mut()
            .find(|p| p.id == project.id)
            .expect("just adopted");
        if only {
            // Worked out for all the same, as `folder`'s own place goes by
            // how many there are, and the preview showed that one.
            let others = p.folders.iter_mut().filter(|f| f.id != folder);
            for f in others.filter(|f| !placed.contains(&f.id)) {
                f.local_path = None;
            }
        }
        let f = p
            .folders
            .iter()
            .find(|f| f.id == folder)
            .expect("just adopted");
        let root = f
            .local_path
            .clone()
            .expect("adopt gives every folder a path");
        // Returning an error here saves nothing, so a refused push leaves
        // this computer's projects as they were.
        if root.display().to_string() != expected_path {
            return Err(moved(&me));
        }
        writing.reserve(&root).map_err(|e| e.to_string())?;
        Ok(root)
    })
    .await;
    let root = match adopted {
        Ok(r) => r,
        Err(e) if e.to_string() == moved(&me) => return refused(moved(&me)),
        Err(e) => return refused(format!("Could not set up the project here: {e:#}")),
    };
    if let Err(e) = std::fs::create_dir_all(&root) {
        return refused(format!("Could not create {}: {e}", root.display()));
    }
    let applier = match Applier::receiving(root.clone(), &ctx.shared.store, &project) {
        Ok(a) => a,
        Err(e) => return refused(e.to_string()),
    };
    // The preview's scan found them, so nothing walks the folder again.
    let found = state.leftovers.remove(&(project.id, folder));
    let cleared = {
        let root = root.clone();
        let found = found.unwrap_or_default();
        tokio::task::spawn_blocking(move || clear_leftovers(&root, &found)).await
    };
    match cleared {
        Ok(Ok(0)) => {}
        Ok(Ok(n)) => info!("removed {n} unfinished files left in {}", root.display()),
        Ok(Err(e)) => warn!(
            "could not clear unfinished files in {}: {e}",
            root.display()
        ),
        Err(e) => warn!(
            "clearing unfinished files in {} stopped: {e}",
            root.display()
        ),
    }
    let ((files, folders, removed), bytes, failed, started, used) = match counts {
        Some(counts) => counts,
        None => {
            let started = Instant::now();
            let used = GrantUse::of(ctx, state, project.id, PUSH_FILES, Some(started)).await;
            ((0, 0, 0), 0, 0, started, used)
        }
    };
    info!(
        "{} began pushing to {}; setup took {:.1} s",
        ctx.peer.name,
        root.display(),
        setup.elapsed().as_secs_f64()
    );
    state.push = Some(PushState {
        project: project.id,
        folder,
        applier,
        writing,
        files,
        folders,
        removed,
        bytes,
        failed,
        started,
        used,
    });
    Response::Ok
}

fn moved(me: &str) -> String {
    format!("The folder on {me} changed since the preview. Preview again.")
}

async fn end(ctx: &Ctx<'_>, state: &mut SessionState) -> Response {
    let Some(push) = state.push.take() else {
        return refused(NO_PUSH);
    };
    if !push.writing.held() {
        return refused(TAKEN);
    }
    let peer = ctx.peer.id;
    let (project, files, failed) = (push.project, push.files, push.failed);
    let (folders, removed) = (push.folders, push.removed);
    let kept = push.applier.kept();
    let mb = push.bytes as f64 / 1e6;
    let secs = push.started.elapsed().as_secs_f64();
    if let Err(e) = record_transfer(
        ctx.shared,
        project,
        peer,
        Direction::Push,
        files,
        StartedBy::Peer,
    )
    .await
    {
        warn!("could not record the push: {e:#}");
    }
    if failed == 0 {
        info!(
            "{} pushed {files} files ({mb:.1} MB) in {secs:.1} s",
            ctx.peer.name
        );
    } else {
        warn!(
            "{} pushed {files} files ({mb:.1} MB) in {secs:.1} s; {failed} could not be applied",
            ctx.peer.name
        );
    }
    if let Some(used) = push.used {
        used.end(failed != 0);
    }
    let _ = ctx.shared.events.send(NetEvent::Received {
        project,
        peer,
        files,
        folders,
        removed,
        kept,
        failed,
    });
    Response::Ok
}
