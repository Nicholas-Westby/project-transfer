//! One look at both computers' copies of a project: every folder scanned
//! on each side and its files counted for the side that changed them. Sync
//! picks its way from it, and a check for changes (`check`) shows it.

use super::baseline::{Baseline, KeptBy};
use super::changed::Paths;
use super::check::Known;
use super::home::home_hint;
use super::link;
use super::look_folders::{Both, folders};
use super::prepare::unexpected;
use super::preview::TransferRequest;
use super::scans::{Ask, Ctx, Hashes, Scans};
use super::sync_count::{Tally, tally_folder};
use crate::ignore_rules::{IgnoreSpec, Matcher};
use crate::manifest::{Kind, Manifest, compare, compose_for};
use crate::model::{InstanceSettings, Os, Project};
use crate::net::{Connection, Shared};
use crate::protocol::{ProjectSummary, RemoteProject, Request, Response};
use anyhow::anyhow;
use std::collections::{HashMap, HashSet};

/// What a look found.
pub(super) struct Looked {
    /// This computer's project, under the ids the other computer knows it
    /// by, if it has it.
    pub(super) local: Option<Project>,
    /// The other computer's project, if it has it.
    pub(super) info: Option<RemoteProject>,
    pub(super) tally: Tally,
    /// The files counted, by path, when the look was asked to list them.
    pub(super) paths: Option<Paths>,
    /// Folders compared with what both held after their last transfer.
    pub(super) compared: u32,
    /// What it read, for the preview to use rather than read again.
    pub(super) scans: Scans,
}

/// Scans both copies of `req.project` and counts each side's newer files,
/// and lists them in `list`, if given. `theirs` is the other computer's list of
/// projects. With `known`, the look is a check for changes, which hashes
/// only what `known` can't answer.
pub(super) async fn look(
    conn: &mut Connection,
    shared: &Shared,
    req: &TransferRequest,
    theirs: &[ProjectSummary],
    known: Option<&mut Known>,
    list: Option<Paths>,
) -> anyhow::Result<Looked> {
    // Scanned under the ids the preview uses, as `prepare` does.
    let mut projects = shared.projects.read().await.clone();
    let mut project = req.project;
    if let Some(l) = link::plan(conn, &projects, req.project, theirs).await? {
        link::rekey(&mut projects, l.from, l.to, &l.folders).map_err(|e| anyhow!(e))?;
        project = l.to;
    }
    let info = match conn.request(&Request::ProjectInfo { project }).await? {
        Response::ProjectInfo(info) => info,
        other => return Err(unexpected(conn, "the project request", other)),
    };
    let settings = shared.settings.read().await.clone();
    let mut spec = IgnoreSpec::for_project(&settings, req.project);
    spec.send_everything = req.send_everything;
    let matcher = Matcher::new(&spec)?;
    let local = projects.into_iter().find(|p| p.id == project);
    // What both held after their last transfer tells which side changed a
    // file.
    let with_you = info.as_ref().is_some_and(|i| i.last_with_you);
    let kept_by = KeptBy::find(shared, local.as_ref(), req.peer, with_you).await;
    let recorded = !matches!(kept_by, KeptBy::Nobody);
    let mut ctx = Ctx {
        history: &shared.store.recovery,
        conn,
        spec,
        matcher,
        project,
        warnings: Vec::new(),
        left_out: Vec::new(),
        scans: Scans::default(),
        want_baseline: matches!(kept_by, KeptBy::There),
        check: known.is_some(),
    };
    let mut tally = Tally::default();
    let mut look = Look {
        settings: &settings,
        home: shared.home.as_deref(),
        kept_by,
        known,
        paths: list,
    };
    let mut compared = 0;
    for f in folders(local.as_ref(), info.as_ref()) {
        compared += u32::from(look.folder(&mut ctx, &f, &mut tally).await?);
    }
    // Only computers that last moved the project with each other can have
    // a record of it; between others, files one lacks always count as new.
    if !recorded {
        tally.unrecorded = 0;
    }
    let Ctx {
        mut scans,
        spec,
        matcher,
        ..
    } = ctx;
    scans.rules = Some((spec, matcher));
    Ok(Looked {
        local,
        info,
        tally,
        paths: look.paths,
        compared,
        scans,
    })
}

/// What counting a folder needs besides the folder.
struct Look<'a> {
    settings: &'a InstanceSettings,
    home: Option<&'a std::path::Path>,
    kept_by: KeptBy,
    /// For a check: what earlier checks learned by hashing.
    known: Option<&'a mut Known>,
    /// For a compare: the files counted, by path.
    paths: Option<Paths>,
}

/// A folder of the project that isn't where this computer keeps it, so
/// its files can't be counted: asking again won't help until its user
/// finds it.
#[derive(Debug)]
pub struct FolderMissing(String);

impl std::fmt::Display for FolderMissing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FolderMissing {}

impl Look<'_> {
    /// Scans one folder on both computers, adds its files to `tally`, and
    /// keeps the scans and hashes in `ctx` for the preview. Returns whether
    /// it had what both held after the last transfer to compare with.
    async fn folder(
        &mut self,
        ctx: &mut Ctx<'_>,
        f: &Both,
        tally: &mut Tally,
    ) -> anyhow::Result<bool> {
        let check = self.known.is_some();
        if let (true, Some(path)) = (check, &f.missing) {
            // Counted, its files would read as changes there, for a pull to
            // put back where a drive may only be unplugged.
            return Err(FolderMissing(format!(
                "{} isn't at {} on this computer any more, so the two copies can't be compared. \
                 Connect the drive it was on, or choose where it is now with Change folder \
                 here… in the folder's … menu.",
                f.name,
                path.display()
            ))
            .into());
        }
        if f.here.is_none() && !f.there {
            return Ok(false);
        }
        if let Some(p) = self.paths.as_mut() {
            p.folder = f.name.clone();
            if let Some(l) = &mut p.listing {
                l.start(f.id, &f.name);
            }
        }
        if check && !f.there {
            return only_here(ctx, f, tally, self.paths.as_mut()).await;
        }
        let hint = f
            .here
            .as_deref()
            .zip(self.home)
            .and_then(|(root, home)| home_hint(root, &self.settings.projects_folder, home));
        let ask = Ask {
            folder: f.id,
            folder_name: &f.name,
            project_name: &f.project_name,
            multi: f.multi,
            hint,
        };
        let mut remote = ctx.remote_scan(ask).await?;
        let compose = compose_for(remote.os);
        let mut here = match &f.here {
            Some(root) => Some(
                ctx.local_scan(root.clone(), remote.os, remote.manifest.conditions.as_ref())
                    .await?,
            ),
            None => None,
        };
        // "Send everything" changes what moves, not which way.
        let paired = ctx.matcher.for_pair(
            here.as_mut().unwrap_or(&mut Manifest::default()),
            &mut remote.manifest,
        );
        // Its default location could hold an unrelated copy.
        let there = (remote.set_up && remote.exists).then_some(&remote.manifest);
        let mut same = HashSet::new();
        if let (Some(root), Some(mine), Some(theirs)) = (&f.here, &here, there) {
            let needs = compare(mine, theirs).needs_hash;
            let ask = match self.known.as_deref() {
                Some(k) => {
                    let (known_same, ask) = k.recall(f.id, &needs, mine, theirs);
                    same = known_same;
                    ask
                }
                None => needs.clone(),
            };
            let mut hashes = Hashes::default();
            if !ask.is_empty() {
                hashes = ctx.hashes(f.id, root.clone(), &ask).await?;
                let (local, remote_hashes) = &hashes;
                let matched = |r: &&String| {
                    local
                        .get(*r)
                        .is_some_and(|h| remote_hashes.get(*r) == Some(h))
                };
                same.extend(ask.iter().filter(matched).cloned());
            }
            if let Some(k) = self.known.as_deref_mut() {
                k.keep(f.id, &needs, &hashes, mine, theirs);
            }
            if !ask.is_empty() {
                ctx.scans.hashes.insert(f.id, hashes);
            }
        }
        let windows = Os::current() == Os::Windows || remote.os == Os::Windows;
        let both: Option<Baseline> = self.kept_by.folder(f.id, &remote);
        let both = both.as_ref();
        match &paired.usual() {
            Some(u) => {
                let mine = here.as_ref().map(|m| kept(m, u));
                let theirs = there.map(|m| kept(m, u));
                let (mine, theirs) = (mine.as_ref(), theirs.as_ref());
                tally_folder(
                    tally,
                    mine,
                    theirs,
                    &same,
                    both,
                    windows,
                    self.paths.as_mut(),
                );
            }
            None => {
                let paths = self.paths.as_mut();
                tally_folder(tally, here.as_ref(), there, &same, both, windows, paths);
            }
        }
        if let (Some(root), Some(m)) = (&f.here, here) {
            ctx.scans.local.insert((root.clone(), compose), m);
        }
        ctx.scans.remote.insert(f.id, remote);
        Ok(both.is_some())
    }
}

/// A check's count of a folder the other computer's project lacks: every
/// file here. Only a preview needs where it would go there, and finding
/// that out scans the place there, which may be a big folder.
async fn only_here(
    ctx: &mut Ctx<'_>,
    f: &Both,
    tally: &mut Tally,
    paths: Option<&mut Paths>,
) -> anyhow::Result<bool> {
    if let Some(root) = &f.here {
        // Known once a folder of the project has been scanned there.
        let os = ctx.conn.peer_os().unwrap_or(Os::current());
        let mine = ctx.local_scan(root.clone(), os, None).await?;
        let windows = Os::current() == Os::Windows || os == Os::Windows;
        tally_folder(
            tally,
            Some(&mine),
            None,
            &HashSet::new(),
            None,
            windows,
            paths,
        );
    }
    Ok(false)
}

/// `m` without what `usual` leaves out.
fn kept(m: &Manifest, usual: &Matcher) -> Manifest {
    let mut seen = HashMap::new();
    Manifest {
        entries: m
            .entries
            .iter()
            .filter(|e| !usual.leaves_out_with(&e.rel, e.kind == Kind::Dir, &mut seen))
            .cloned()
            .collect(),
        ..Default::default()
    }
}
