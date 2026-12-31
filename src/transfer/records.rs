//! Who keeps what both computers held after their last transfer of a
//! project (`baseline`), and what that record is worth. The one that started
//! the transfer keeps it, one for each computer that the project goes to
//! (`recorded`), so that a second computer doesn't cost the first its own.

use super::baseline::{Baseline, prints_of};
use super::scans::Scans;
use crate::manifest::Manifest;
use crate::model::{Baselines, FolderId, InstanceId, Os, Project, ProjectId};
use crate::net::Shared;
use crate::plain::fold;
use crate::protocol::FolderScan;
use std::collections::HashSet;
use std::path::Path;
use tracing::warn;

/// Which computer keeps what both held when their last transfer ended.
pub(super) enum KeptBy {
    /// This one, which started it.
    Here(Baselines),
    /// The other one, which sends it with each folder's scan.
    There,
    /// Neither, or the project moved with another computer since.
    Nobody,
}

/// What is on record of a folder: what both held of it, and where it was
/// then, on this computer and on the other one, where that is known.
type Known = (Baseline, Option<[String; 2]>);

impl KeptBy {
    /// Who keeps the record of the last transfer of `local` with `peer`,
    /// as long as neither moved the project with another computer since:
    /// `with_you` is the other computer's word on that.
    pub(super) async fn find(
        shared: &Shared,
        local: Option<&Project>,
        peer: InstanceId,
        with_you: bool,
    ) -> KeptBy {
        let last = local
            .and_then(|p| Some((p.id, p.last_transfer.as_ref()?)))
            .filter(|(_, t)| t.peer == peer && with_you);
        match last {
            Some((_, t)) if t.by_peer => KeptBy::There,
            Some((id, t)) => {
                // Another one is of a transfer before, as the last one could
                // not be written down.
                let kept = stored(shared, id, peer).filter(|b| b.at_ms == t.at_ms);
                KeptBy::Here(kept.unwrap_or_else(|| Baselines::none(peer)))
            }
            None => KeptBy::Nobody,
        }
    }

    fn known(&self, id: FolderId, scan: &FolderScan) -> Option<Known> {
        match self {
            KeptBy::Here(kept) => of_folder(kept, id, scan),
            KeptBy::There => sent(scan),
            KeptBy::Nobody => None,
        }
    }
}

/// The records that a preview goes by.
pub(super) struct Records {
    kept_by: KeptBy,
    /// This computer's own of an earlier transfer between the two, where
    /// `kept_by` has none of it.
    earlier: Option<Baselines>,
    /// Nobody looks the transfer over. A folder that is somewhere else since,
    /// on either computer, can hold anything, such as an old copy, whose old
    /// files would pass for new ones: nothing on record is about that one.
    unseen: bool,
}

/// What is on record of a folder as a pass comes to look at it.
pub(super) struct OnRecord<'a> {
    /// What both held, as far as the two copies tell by now.
    pub(super) both: Option<Baseline>,
    /// This computer's own record as it stands, unless the other one has it.
    pub(super) own: Option<&'a Baselines>,
}

impl Records {
    pub(super) async fn find(
        shared: &Shared,
        local: Option<&Project>,
        peer: InstanceId,
        with_you: bool,
        unseen: bool,
    ) -> Records {
        let kept_by = KeptBy::find(shared, local, peer, with_you).await;
        let earlier = match (&kept_by, local) {
            (KeptBy::Here(_), _) | (_, None) => None,
            (KeptBy::There | KeptBy::Nobody, Some(p)) => stored(shared, p.id, peer),
        };
        Records {
            kept_by,
            earlier,
            unseen,
        }
    }

    /// `find`, or for a pass of a continuous push or pull what its look
    /// settled on, which `scans` has.
    pub(super) async fn after(
        scans: &Scans,
        shared: &Shared,
        local: Option<&Project>,
        peer: InstanceId,
        with_you: bool,
        unseen: bool,
    ) -> Records {
        match &scans.pass {
            Some(own) => Records::only(KeptBy::Here(own.settled(peer))),
            None => Records::find(shared, local, peer, with_you, unseen).await,
        }
    }

    pub(super) fn only(kept_by: KeptBy) -> Records {
        Records {
            kept_by,
            earlier: None,
            unseen: false,
        }
    }

    /// For a pass: the record of the last transfer between the two, whichever
    /// of them has it, also where one of them moved the project with another
    /// computer since. What that one brought is a change like any other, and
    /// goes on by a push that its user has on to keep the two alike.
    pub(super) fn of_pair(shared: &Shared, local: Option<&Project>, peer: InstanceId) -> Records {
        let here = local.and_then(|p| stored(shared, p.id, peer));
        Records {
            unseen: true,
            ..Records::only(here.map_or(KeptBy::There, KeptBy::Here))
        }
    }

    /// Whether the other computer is asked for what it has.
    pub(super) fn asks(&self) -> bool {
        self.own().is_none()
    }

    /// The last transfer's, where this computer has it.
    pub(super) fn own(&self) -> Option<&Baselines> {
        match &self.kept_by {
            KeptBy::Here(kept) => Some(kept),
            KeptBy::There | KeptBy::Nobody => None,
        }
    }

    /// What both held of the folder at `here` after their last transfer, and
    /// what an earlier one between them shows (`newer::Read::own`).
    pub(super) fn of(&self, id: FolderId, here: &Path, scan: &FolderScan) -> [Option<Baseline>; 2] {
        let counts = |(both, then): Known| {
            let as_then = |[a, b]: [String; 2]| {
                same_place(&a, &here.display().to_string(), Os::current())
                    && same_place(&b, &scan.path, scan.os)
            };
            (!self.unseen || then.is_none_or(as_then)).then_some(both)
        };
        let earlier = self.earlier.as_ref();
        let mut own = earlier
            .and_then(|kept| of_folder(kept, id, scan))
            .and_then(counts);
        if let KeptBy::Nobody = self.kept_by
            && let Some(theirs) = sent(scan).and_then(counts)
        {
            own.get_or_insert_default().add(theirs);
        }
        [self.kept_by.known(id, scan).and_then(counts), own]
    }
}

/// What this computer has on record of its last transfer of `project` with
/// `peer`. None where `peer` started the last one between the two: it has
/// the record then.
pub fn stored(shared: &Shared, project: ProjectId, peer: InstanceId) -> Option<Baselines> {
    shared
        .store
        .load_baselines(project, peer)
        .unwrap_or_else(|e| {
            // Without it, a sync infers no removals until the next transfer.
            warn!("{e:#}");
            None
        })
}

/// `stored` for one folder as `peer` asks for it, which is `now` here: with
/// where that was then, on `peer` and on this computer.
pub fn told(
    shared: &Shared,
    (project, folder): (ProjectId, FolderId),
    peer: InstanceId,
    now: &Manifest,
) -> Option<(Vec<u64>, Option<[String; 2]>)> {
    let mut kept = stored(shared, project, peer)?;
    let both = held(&kept, folder, now, Whose::Mine)?;
    let places = kept.places.remove(&folder);
    let theirs_first = places.map(|[here, there]| [there, here]);
    Some((both.all().collect(), theirs_first))
}

fn of_folder(kept: &Baselines, id: FolderId, scan: &FolderScan) -> Option<Known> {
    let both = held(kept, id, &scan.manifest, Whose::Theirs)?;
    Some((both, kept.places.get(&id).cloned()))
}

/// Which computer's copy of a folder a scan is of.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Whose {
    Mine,
    Theirs,
}

/// What both held of the folder `id`, by `now`, the copy of one of the two.
/// Of what was under way (`Baselines::underway`) that is what the computer
/// has that it went to. What the other one has got as well tells nothing: it
/// has it back since, or it never changed. Nor does a copy with nothing in
/// it, which reads like one whose drive is away.
pub(super) fn held(
    kept: &Baselines,
    id: FolderId,
    now: &Manifest,
    whose: Whose,
) -> Option<Baseline> {
    let mut both: Baseline = kept.folders.get(&id)?.iter().copied().collect();
    if let Some([here, there]) = kept.underway.get(&id)
        && !now.entries.is_empty()
    {
        let (to_it, to_the_other) = match whose {
            Whose::Mine => (here, there),
            Whose::Theirs => (there, here),
        };
        let has: HashSet<u64> = now.entries.iter().flat_map(prints_of).collect();
        both.extend(to_it.iter().copied().filter(|p| has.contains(p)));
        both.extend(to_the_other.iter().copied().filter(|p| !has.contains(p)));
    }
    Some(both)
}

fn sent(scan: &FolderScan) -> Option<Known> {
    let prints = scan.baseline.as_ref()?;
    Some((prints.iter().copied().collect(), scan.baseline_at.clone()))
}

/// Whether two paths on a computer that runs `os` lead to one folder, as
/// far as their letters say.
fn same_place(a: &str, b: &str, os: Os) -> bool {
    let plain = |p: &str| match os.ignores_case() {
        true => fold(p).replace('\\', "/"),
        false => p.to_owned(),
    };
    let (a, b) = (plain(a), plain(b));
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

#[cfg(test)]
#[path = "records_tests.rs"]
mod tests;
