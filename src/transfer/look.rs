//! One look at both computers' copies of a project: every folder scanned
//! on each side and its files counted for the side that changed them. Sync
//! picks its way from it, and a check for changes (`check`) shows it.

use super::baseline::Baseline;
use super::changed::Paths;
use super::check::Known;
use super::continuous::{Copies, OfPass};
use super::home::home_hint;
use super::link;
use super::look_folders::{Both, folders};
use super::prepare::unexpected;
use super::preview::TransferRequest;
use super::records::{KeptBy, OnRecord, Records};
use super::scans::{Ask, Ctx, Scans, exec_between};
use super::sync_count::{Tally, tally_folder};
use crate::ignore_rules::{IgnoreSpec, Matcher};
use crate::manifest::{Manifest, compose_for};
use crate::model::{InstanceSettings, Os, Project};
use crate::net::{Connection, Shared};
use crate::protocol::{ProjectSummary, RemoteProject, Request, Response};
use anyhow::anyhow;
use std::collections::HashSet;
use std::path::Path;

mod alike;

use alike::{kept, only_here};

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

/// What a look is for. A sync's is for nothing else than its preview.
#[derive(Default)]
pub(super) struct For<'a> {
    /// A check for changes, which hashes only what this can't answer.
    pub(super) known: Option<&'a mut Known>,
    /// Lists the files it counts.
    pub(super) list: Option<Paths>,
    /// A pass of a continuous push or pull, with its own record of what
    /// both held.
    pub(super) pass: Option<OfPass<'a>>,
}

/// Scans both copies of `req.project` and counts each side's newer files.
/// `theirs` is the other computer's list of projects.
pub(super) async fn look(
    conn: &mut Connection,
    shared: &Shared,
    req: &TransferRequest,
    theirs: &[ProjectSummary],
    what: For<'_>,
) -> anyhow::Result<Looked> {
    let For { known, list, pass } = what;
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
    let (records, recorded, want_baseline) = match pass {
        Some(_) => {
            let records = Records::of_pair(shared, local.as_ref(), req.peer);
            let asks = records.asks();
            (records, true, asks)
        }
        None => {
            let kept_by = KeptBy::find(shared, local.as_ref(), req.peer, with_you).await;
            let recorded = !matches!(kept_by, KeptBy::Nobody);
            let asks = matches!(kept_by, KeptBy::There);
            (Records::only(kept_by), recorded, asks)
        }
    };
    let mut ctx = Ctx {
        history: &shared.store.recovery,
        conn,
        spec,
        matcher,
        project,
        warnings: Vec::new(),
        left_out: Vec::new(),
        scans: Scans {
            pass: pass.map(|p| p.record()),
            ..Default::default()
        },
        want_baseline,
        check: known.is_some(),
    };
    let mut tally = Tally::default();
    let mut look = Look {
        settings: &settings,
        home: shared.home.as_deref(),
        records,
        known,
        paths: list,
        pass,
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
    records: Records,
    /// For a check: what earlier checks learned by hashing.
    known: Option<&'a mut Known>,
    /// For a compare: the files counted, by path.
    paths: Option<Paths>,
    pass: Option<OfPass<'a>>,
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
        let away = f.missing.as_ref().filter(|_| check);
        let of_pass = self.pass.and(ctx.scans.pass.as_mut());
        if let (Some(_), Some(record)) = (away, of_pass) {
            // It goes on with the others.
            record.away.insert(f.id);
        } else if let Some(path) = away {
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
        let mut none = Manifest::default();
        let mine = here.as_mut().unwrap_or(&mut none);
        let paired = ctx.matcher.for_pair(mine, &mut remote.manifest);
        let os = (Os::current(), remote.os);
        exec_between(mine, &mut remote.manifest, os.into());
        if let (Some(p), Some(root), Some(m)) = (self.pass, &f.here, &mut here) {
            p.scanned_here(ctx.scans.pass.as_mut(), f.id, root, m);
        }
        // Its default location could hold an unrelated copy.
        let there = (remote.set_up && remote.exists).then_some(&remote.manifest);
        let (mut same, mut differ) = (HashSet::new(), false);
        if let (Some(root), Some(mine), Some(theirs)) = (&f.here, &here, there) {
            (same, differ) = self.alike(ctx, (f.id, root), mine, theirs).await?;
        }
        let ours = f.here.as_deref().or(away.map(|p| &**p));
        let ours = ours.unwrap_or(Path::new(""));
        let [both, _]: [Option<Baseline>; 2] = self.records.of(f.id, ours, &remote);
        let both = match self.pass.zip(ctx.scans.pass.as_mut()) {
            Some((p, record)) => {
                let copies = Copies {
                    places: [ours.display().to_string(), remote.path.clone()],
                    here: here.as_ref(),
                    there,
                    same: &same,
                    direction: p.direction,
                    differ,
                };
                let own = self.records.own();
                p.kept.settle(f.id, OnRecord { both, own }, &copies, record)
            }
            None => both,
        };
        if away.is_some() {
            ctx.scans.remote.insert(f.id, remote);
            return Ok(both.is_some());
        }
        let both = both.as_ref();
        match &paired.usual() {
            Some(u) => {
                let mine = here.as_ref().map(|m| kept(m, u));
                let theirs = there.map(|m| kept(m, u));
                let (mine, theirs) = (mine.as_ref(), theirs.as_ref());
                tally_folder(tally, mine, theirs, &same, both, os, self.paths.as_mut());
            }
            None => {
                let paths = self.paths.as_mut();
                tally_folder(tally, here.as_ref(), there, &same, both, os, paths);
            }
        }
        if let (Some(root), Some(m)) = (&f.here, here) {
            ctx.scans.local.insert((root.clone(), compose), m);
        }
        ctx.scans.remote.insert(f.id, remote);
        Ok(both.is_some())
    }
}
