//! How a push begins on the computer that it goes to: whether it may, where
//! the folder is there, and by what each file of it is held.

use super::push_state::{OVER, PushState};
use super::{Ctx, GrantUse, SessionState, refused};
use crate::model::{FolderId, Project};
use crate::protocol::Response;
use crate::remote_commands::PUSH_FILES;
use crate::transfer::projects::{adopt, update_projects};
use crate::transfer::{Applier, ByPass, clear_leftovers, validate_name};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;
use tracing::{info, warn};

/// Which folder a push begins with and where the preview said it lands.
pub(super) struct Landing<'a> {
    pub(super) folder: FolderId,
    pub(super) expected_path: &'a str,
    pub(super) hints: &'a HashMap<FolderId, PathBuf>,
    /// No other folder gets a place.
    pub(super) only: bool,
    pub(super) pass: Option<uuid::Uuid>,
    pub(super) bound: bool,
    pub(super) own_times: bool,
}

pub(super) async fn begin(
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
        pass,
        bound,
        own_times,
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
    // What a pass or a bound push may write over is what its own look found
    // here.
    let found = state.scanned.get(&(project.id, folder)).cloned();
    let bound = match (bound, &found) {
        (true, None) => return refused("The folder on the receiving computer wasn't looked at."),
        (bound, _) => found.clone().filter(|_| bound),
    };
    let pass = match pass.map(|id| {
        let of = ctx.shared.continuous.pass(ctx.peer.id, id, project.id);
        of.zip(found)
    }) {
        Some(None) => return refused(OVER),
        Some(of) => of,
        None => None,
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
                p.event,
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
        // A pass brings files alone, into folders that have their place.
        if ctx.by_offer || pass.is_some() {
            // Ignore the sender's paths and metadata. Recheck permission
            // inside the same lock as the destination.
            let granted = || crate::remote_commands::may_push(all, project.id, ctx.peer.id);
            if ctx.by_offer && !granted() {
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
    let (applier, pass) = match pass {
        Some((of, found)) => {
            let by = ByPass {
                found,
                spare: of.spare.clone(),
                taken: of.came.taken.clone(),
            };
            (applier.for_pass(by), Some(of))
        }
        None => match bound {
            Some(found) => (applier.for_pass(ByPass::of_one(found)), None),
            None => (applier, None),
        },
    };
    let steps = match &pass {
        Some(of) => of.steps.clone(),
        None => ctx.shared.continuous.push_begins(ctx.peer.id, project.id),
    };
    let applier = applier.until(steps.over.clone());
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
    let ((files, folders, removed), bytes, failed, started, used, event) = match counts {
        Some(counts) => counts,
        None => {
            let started = Instant::now();
            // A continuous push is one use of it, for as long as it is on.
            let used = match pass {
                Some(_) => None,
                None => GrantUse::of(ctx, state, project.id, PUSH_FILES, Some(started)).await,
            };
            let event = ctx.shared.transfer_events.start(
                project.id,
                ctx.peer.id,
                crate::model::Direction::Push,
                true,
                pass.is_some(),
            );
            ((0, 0, 0), 0, 0, started, used, event)
        }
    };
    if pass.is_none() {
        info!(
            "{} began pushing to {}; setup took {:.1} s",
            ctx.peer.name,
            root.display(),
            setup.elapsed().as_secs_f64()
        );
    }
    state.push = Some(PushState {
        event,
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
        pass,
        steps,
        own_times,
    });
    Response::Ok
}

fn moved(me: &str) -> String {
    format!("The folder on {me} changed since the preview. Preview again.")
}
