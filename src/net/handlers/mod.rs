//! Data requests (manifests, hashes, files, pushes, commands). Every call here
//! has already passed the permission gate in `gate`, and every path from the
//! network is validated before it touches the disk or the ignore rules.

use super::Shared;
use crate::core::Outcome;
use crate::ignore_rules::Matcher;
use crate::manifest::{Reads, compose_for};
use crate::model::{FolderId, Os, Peer, ProjectId};
use crate::net::transfer_events::Counts;
use crate::protocol::{FolderScan, Request, Response, write_msg};
use crate::transfer::commands::{exchange_commands, taken_in};
use crate::transfer::home::resolve;
use crate::transfer::projects::default_path;
use crate::transfer::{AsScanned, ignored, records};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info};

mod approve_files;
mod continuous;
mod details;
mod folders;
mod grant_use;
mod groups;
pub mod note_files;
mod peek;
pub mod proposals;
mod pull;
mod push;
mod push_begin;
mod push_file;
mod push_state;
pub mod remote_run;
mod scanned;
mod status;
pub(super) use grant_use::GrantUse;
pub(super) use push_state::hangs;
use status::Check;

pub struct Ctx<'a> {
    pub shared: &'a Shared,
    /// Re-read from the stored peers for this request.
    pub peer: &'a Peer,
    #[allow(dead_code)]
    pub remote: SocketAddr,
    /// The request is answered only because the peer is ticked for the
    /// project's Pull files or Push files (`net::offer`). Only the
    /// folders chosen on this computer are in scope.
    pub by_offer: bool,
}

/// Per-connection state.
#[derive(Default)]
pub struct SessionState {
    pub(super) approved: Option<std::sync::Arc<crate::core::Approval>>,
    /// Folders this connection scanned, so `Hashes` reads the same place
    /// even for a folder this computer has not set up yet.
    roots: HashMap<(ProjectId, FolderId), PathBuf>,
    /// Temp files those scans found an unfinished transfer left, which a
    /// push into the folder clears without walking it again. A push on a
    /// connection that never scanned the folder clears none.
    leftovers: HashMap<(ProjectId, FolderId), Vec<PathBuf>>,
    /// What the asking computer runs, as it said when it asked for a folder
    /// scan; older versions don't say.
    peer_os: Option<Os>,
    /// The folders as this connection's last look found them, for a pass or a
    /// push that is bound to it.
    scanned: HashMap<(ProjectId, FolderId), Arc<AsScanned>>,
    push: Option<push_state::PushState>,
    /// The pull that goes on, from its first file on. One whose end was
    /// refused stays until another begins or the connection ends.
    pull: Option<pull::Pull>,
    /// The file that `ReadFile` last read a part of, so that the log names
    /// each look once.
    looked: Option<(ProjectId, FolderId, String)>,
    /// Where a continuous push or pull asked over it.
    line: Option<super::continuous::Line>,
}

impl SessionState {
    /// A write without a project id is scoped by this connection's BeginPush.
    pub(super) fn destination(&self) -> Option<(ProjectId, FolderId, &std::path::Path)> {
        let push = self.push.as_ref()?;
        Some((push.project, push.folder, push.applier.root()))
    }

    /// Told once the continuous push is over of which a pass goes on over
    /// this connection, if one does.
    pub(super) fn pass(&self) -> Option<CancellationToken> {
        Some(self.push.as_ref()?.pass.as_ref()?.steps.over.clone())
    }
}

/// How what another computer did here came to its end.
fn ended(failed: bool) -> Outcome {
    match failed {
        true => Outcome::Failed,
        false => Outcome::Completed,
    }
}

/// Writes its own reply, so a handler can follow a header with raw bytes.
pub async fn handle<S: AsyncRead + AsyncWrite + Unpin + Send>(
    ctx: &Ctx<'_>,
    state: &mut SessionState,
    stream: &mut S,
    req: Request,
) -> anyhow::Result<()> {
    let ends = matches!(req, Request::EndPush | Request::EndPull { .. });
    let reply = match req {
        Request::ApproveFiles { project, command } => {
            approve_files::ask(ctx, state, stream, project, command).await?
        }
        Request::Manifest {
            project,
            folder,
            ignore,
            folder_name,
            project_name,
            multi_folder,
            from_os,
            home_hint,
            name_ignored_dirs,
            want_baseline,
            check,
            pass,
            quick,
            bound,
        } => {
            let names = Names {
                project: &project_name,
                folder: &folder_name,
                multi: multi_folder,
                hint: home_hint.as_deref(),
            };
            // The look that a transfer begins with. Nothing else of the same
            // computer writes into it by then, and a check moves nothing.
            if pass.is_some() || !check {
                ctx.shared.continuous.settle(ctx.peer.id, project).await;
            }
            let listing = Listing {
                ignore,
                from_os,
                name_ignored_dirs,
                want_baseline,
                check: check || pass.is_some(),
                pass,
                quick,
                bound,
            };
            manifest(ctx, state, project, folder, names, listing).await
        }
        ref held @ Request::Continuous { .. } => {
            let line = || ctx.shared.continuous.line();
            state.line.get_or_insert_with(line);
            continuous::hold(ctx, stream, held).await?
        }
        Request::EndContinuous { id } => continuous::ended(ctx, id),
        Request::Hashes {
            project,
            folder,
            paths,
        } => scanned::hashes(ctx, state, project, folder, paths).await,
        Request::CountFiles {
            project,
            folder,
            dirs,
        } => scanned::count_files(ctx, state, project, folder, dirs).await,
        Request::ExchangeCommands {
            project,
            commands,
            shared,
        } => {
            let theirs = taken_in(&commands);
            match exchange_commands(ctx.shared, project, &theirs, shared.as_deref()).await {
                // An asker that sent none can't read them back.
                Ok((commands, library)) if shared.is_some() => Response::CommandsWithShared {
                    commands,
                    shared: library,
                },
                Ok((commands, _)) => Response::Commands(commands),
                Err(e) => refused(format!("Could not save the commands: {e:#}")),
            }
        }
        Request::GetFile {
            project,
            folder,
            rel,
        } => {
            pull::asked(ctx, state, project, folder, &rel).await;
            return pull::get_file(ctx, stream, project, folder, &rel).await;
        }
        Request::ReadFile {
            project,
            folder,
            rel,
            max,
            from,
        } => {
            let of = (project, folder);
            return peek::read_file(ctx, state, stream, of, &rel, (from, max)).await;
        }
        Request::ReadStill {
            project,
            folder,
            rel,
        } => return peek::read_still(ctx, stream, (project, folder), &rel).await,
        Request::EndPull {
            project,
            files,
            removed,
            failed,
            pass,
        } => {
            let counts = Counts {
                files,
                removed,
                failed,
            };
            pull::end(ctx, state, project, counts, pass).await
        }
        Request::SyncProject {
            project,
            home_hints,
        } => details::sync(ctx, project, home_hints).await,
        Request::SetFolderPath {
            project,
            folder,
            path,
        } => details::set_path(ctx, project, folder, &path).await,
        Request::ScratchpadFiles {
            note,
            items,
            replaces,
        } => {
            return note_files::receive(ctx, stream, note, items, replaces).await;
        }
        Request::RunRemote { run, files } => {
            return remote_run::run(ctx, stream, run, files).await;
        }
        Request::CompareProject {
            project,
            command,
            from_os,
        } => status::check(ctx, state, project, command, from_os, Check::Compare).await,
        Request::TransferStatus {
            project,
            command,
            from_os,
            summary,
        } => {
            status::check(
                ctx,
                state,
                project,
                command,
                from_os,
                Check::Status(summary),
            )
            .await
        }
        Request::RunEvents { after, wait } => {
            ctx.shared
                .run_events
                .read(ctx.shared, ctx.peer, after, wait)
                .await
        }
        Request::Scratchpad(note) => {
            let (reply, answer) = tokio::sync::oneshot::channel();
            let _ = ctx.shared.events.send(super::NetEvent::Scratchpad {
                peer: ctx.peer.id,
                fingerprint: ctx.peer.fingerprint.clone(),
                note,
                reply,
            });
            answer
                .await
                .unwrap_or_else(|_| refused("Scratchpad unavailable. Try again."))
        }
        Request::Notify(note) => {
            let (reply, answer) = tokio::sync::oneshot::channel();
            let request = super::NetEvent::Notification {
                peer: ctx.peer.id,
                fingerprint: ctx.peer.fingerprint.clone(),
                note,
                reply,
            };
            let _ = ctx.shared.events.send(request);
            answer.await.unwrap_or_else(|_| {
                refused("This computer couldn't take the notification. Try again.")
            })
        }
        Request::CommandGroups { projects } => groups::told(ctx, &projects).await,
        req @ (Request::Propose { .. }
        | Request::ProposalState { .. }
        | Request::WithdrawProposal { .. }) => proposals::answer(ctx, req).await,
        Request::PutFile {
            rel,
            size,
            mtime_ms,
            exec,
        } => {
            let file = push::Incoming {
                rel: &rel,
                size,
                mtime_ms,
                exec,
            };
            push_file::put_file(ctx, state, stream, file).await?
        }
        other => push::handle(ctx, state, other).await,
    };
    if ends {
        state.approved = None;
    }
    write_msg(stream, &reply).await
}

pub(super) fn refused(reason: impl Into<String>) -> Response {
    Response::Refused {
        reason: reason.into(),
    }
}

/// The stored path of a folder this computer has set up.
pub(super) async fn stored_root(
    shared: &Shared,
    project: ProjectId,
    folder: FolderId,
) -> Option<PathBuf> {
    shared
        .projects
        .read()
        .await
        .iter()
        .find(|p| p.id == project)?
        .folders
        .iter()
        .find(|f| f.id == folder)?
        .local_path
        .clone()
}

struct Names<'a> {
    project: &'a str,
    folder: &'a str,
    multi: bool,
    hint: Option<&'a str>,
}

/// How the asking computer wants its folder listed.
struct Listing {
    ignore: crate::ignore_rules::IgnoreSpec,
    from_os: Option<Os>,
    name_ignored_dirs: bool,
    want_baseline: bool,
    check: bool,
    pass: Option<uuid::Uuid>,
    quick: bool,
    bound: bool,
}

async fn manifest(
    ctx: &Ctx<'_>,
    state: &mut SessionState,
    project: ProjectId,
    folder: FolderId,
    names: Names<'_>,
    listing: Listing,
) -> Response {
    let started = Instant::now();
    let (root, set_up) = match stored_root(ctx.shared, project, folder).await {
        Some(p) => (p, true),
        // Where a push would put the folder goes by names and a place the
        // asker sends, and is looked at on disk: not for this asker.
        None if ctx.by_offer => return Response::Manifest(Box::new(folders::not_set_up())),
        None => {
            let pf = ctx.shared.settings.read().await.projects_folder.clone();
            let projects = ctx.shared.projects.read().await;
            let (pn, fname) = (names.project, names.folder);
            let hint = names
                .hint
                .and_then(|h| resolve(ctx.shared.home.as_deref(), h));
            let hint = hint.as_deref();
            match default_path(
                &pf,
                &projects,
                project,
                pn,
                folder,
                fname,
                names.multi,
                hint,
            ) {
                Ok(p) => (p, false),
                Err(reason) => return refused(reason),
            }
        }
    };
    if let Err(e) = ctx.shared.store.recovery.check_root(&root) {
        return refused(e.to_string());
    }
    let matcher = match Matcher::new(&listing.ignore) {
        Ok(m) => m,
        Err(e) => return refused(format!("The ignore list is not valid: {e:#}")),
    };
    let scan_root = root.clone();
    let compose = listing.from_os.is_some_and(compose_for);
    let named = listing.name_ignored_dirs;
    let reads = match listing.pass.filter(|_| listing.quick) {
        Some(id) => ctx.shared.continuous.reads((ctx.peer.id, id), folder),
        None => Reads::Files,
    };
    let scanned = tokio::task::spawn_blocking(move || {
        let mut m = ignored::scan(&scan_root, &matcher, compose, reads)?;
        // An older version's preview counts on every ignored file in these.
        if !named {
            ignored::count_all(&scan_root, &mut m)?;
        }
        anyhow::Ok(m)
    })
    .await;
    let mut manifest = match scanned {
        Ok(Ok(m)) => m,
        Ok(Err(e)) => return refused(format!("Could not read {}: {e:#}", root.display())),
        Err(e) => return refused(format!("Scanning {} stopped: {e}", root.display())),
    };
    // A preview the other computer shows is built from this; say what it saw
    // and how long that took. Checks for changes come every few minutes.
    let (seen, took) = (manifest.entries.len(), started.elapsed().as_secs_f64());
    let note = if set_up { "" } else { ", not set up here yet" };
    if listing.check {
        debug!(
            "{} looked at {} for changes: {seen} entries in {took:.1} s{note}",
            ctx.peer.name,
            root.display()
        );
    } else {
        info!(
            "{} looked at {} for a preview: {seen} entries in {took:.1} s{note}",
            ctx.peer.name,
            root.display()
        );
    }
    let of = (project, folder);
    if set_up && (listing.pass.is_some() || listing.bound) {
        let found = Arc::new(AsScanned::of(root.clone(), &manifest));
        state.scanned.insert(of, found);
    } else {
        state.scanned.remove(&of);
    }
    let on = listing.pass.filter(|_| set_up);
    let on = on.and_then(|id| ctx.shared.continuous.pass(ctx.peer.id, id, project));
    if let Some(on) = on {
        on.spare.times_as_sent(&root, &mut manifest);
    }
    state.roots.insert(of, root.clone());
    let leftovers = std::mem::take(&mut manifest.leftovers);
    state.leftovers.insert(of, leftovers);
    state.peer_os = listing.from_os;
    let asked = listing.want_baseline;
    let kept = asked.then(|| records::told(ctx.shared, of, ctx.peer.id, &manifest));
    let (baseline, baseline_at) = kept.flatten().unzip();
    Response::Manifest(Box::new(FolderScan {
        manifest,
        path: root.display().to_string(),
        exists: root.is_dir(),
        set_up,
        os: Os::current(),
        baseline,
        baseline_at: baseline_at.flatten(),
    }))
}
