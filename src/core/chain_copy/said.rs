//! What a push or a pull that is a step of a chain says: what it left out,
//! why it copied nothing, how far it is and what became of the files. A
//! person looked none of it over, so what went from the computer that got
//! the files is named, and whose change it was.

use super::super::chain_built_in::{Doing, Other};
use super::super::chain_steps::Steps;
use super::super::transfer_words::done_sentence;
use crate::chain::starting;
use crate::manifest::{Change, Kind};
use crate::model::Direction;
use crate::plain::line;
use crate::transfer::{self, Failed, FolderPreview, OnlyHere, Preview, Progress, Summary};
use crate::units::size;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

/// How many files of one kind are named.
const NAMED: usize = 20;
/// How often it says how far it is.
const TOLD: Duration = Duration::from_secs(1);

/// The two computers of a copy as its output calls them.
pub(super) struct Whose<'a> {
    /// The one that the files come from.
    pub(super) from: &'a str,
    /// The one that gets them.
    pub(super) to: &'a str,
}

impl<'a> Whose<'a> {
    pub(super) fn of(d: Direction, doing: &Doing<'a>, other: &'a Other) -> Whose<'a> {
        let (here, there) = (doing.here, other.name.as_str());
        let (from, to) = match d {
            Direction::Push => (here, there),
            Direction::Pull => (there, here),
        };
        Whose { from, to }
    }

    /// Why `p` isn't to run where it would leave a folder without a file:
    /// more likely than not something went wrong on the computer it comes
    /// from, and all of the other one's files would go for it.
    pub(super) fn emptied(&self, p: &Preview) -> Option<String> {
        let gone = |f: &FolderPreview| {
            let files = f.chosen().map(|c| match c {
                Change::RemoveFile(_) => 1,
                Change::RemoveDir { files, ignored, .. } => files + ignored,
                _ => 0,
            });
            files.sum::<u64>()
        };
        let f = p
            .folders
            .iter()
            .find(|f| f.baseline.is_empty() && gone(f) > 0)?;
        let (n, Whose { from, to }) = (gone(f), self);
        let files = match n {
            1 => "the 1 file".to_string(),
            n => format!("all {n} files"),
        };
        Some(format!(
            "Nothing was copied: `{}` has no files on {from}, and a copy of that would remove \
             {files} on {to}. If that is what you want, push or pull it once from the project's \
             page.",
            f.name
        ))
    }
}

impl Steps<'_> {
    /// Leaves out and tells of each folder that one of the two computers has
    /// no place for, on which its user decides on the project's page, or
    /// that isn't there: the drive it is on can be back any moment. Returns
    /// whether that was why for one.
    pub(super) async fn left_out(&self, doing: &Doing<'_>, p: &mut Preview, other: &Other) -> bool {
        for f in &p.left_out {
            // The reason can name a place here.
            match &self.run.asker {
                None => self.show(&format!("Left out `{}`. {}", f.name, f.reason), true),
                Some(_) => self.say(format!("Left out `{}`.", f.name), true).await,
            }
        }
        let on = match p.request.direction {
            Direction::Push => other.name.as_str(),
            Direction::Pull => doing.here,
        };
        let (there, others): (Vec<_>, Vec<_>) = std::mem::take(&mut p.folders)
            .into_iter()
            .partition(FolderPreview::is_there);
        p.folders = there;
        let mut away = false;
        for f in others {
            away |= f.dest_set_up;
            let why = match f.dest_set_up {
                true => format!("whose folder on {on} isn't there just now"),
                false => format!("which has no place on {on} yet"),
            };
            self.say(format!("Left out `{}`, {why}.", f.name), true)
                .await;
        }
        away
    }

    /// Whether the computer that gets the files changed something itself that
    /// `p` would undo, `over` or by bringing back what was removed there. Says
    /// what.
    pub(super) async fn has_changes(
        &self,
        whose: &Whose<'_>,
        p: &Preview,
        over: &[OnlyHere],
    ) -> bool {
        let none = Failed::default();
        let mut changed = taken_lines(p, over, &none, false);
        changed.extend(brought_back(p, &none, "would be brought back"));
        if changed.is_empty() {
            return false;
        }
        let owner = starting(whose.to);
        self.name_each(&format!("{owner} has changes of its own:"), changed, true)
            .await;
        true
    }

    pub(super) async fn nothing_to_copy(&self, whose: &Whose<'_>, p: &Preview) {
        self.names_left(whose, p).await;
        let left = p.folders.iter().any(|f| {
            !f.skipped.is_empty() || !f.left_in_place.is_empty() || !f.unticked.is_empty()
        });
        let text = match (left, p.left_out.is_empty()) {
            (true, _) => "Nothing else to copy.",
            (false, true) => "Nothing to copy: both copies hold the same.",
            (false, false) => {
                "Nothing to copy: the folders that both computers have hold the same."
            }
        };
        self.say(text.into(), false).await;
    }

    /// Says `heading` and under it the first of `lines`, if there are any.
    async fn name_each(&self, heading: &str, lines: Vec<String>, warns: bool) {
        if lines.is_empty() {
            return;
        }
        self.say(heading.into(), warns).await;
        for line in lines.iter().take(NAMED) {
            self.say(format!("  {line}"), warns).await;
        }
        if let Some(more) = lines.len().checked_sub(NAMED + 1) {
            self.say(format!("  and {} more", more + 1), warns).await;
        }
    }

    pub(super) async fn tell_how_far(
        &self,
        doing: &Doing<'_>,
        mut rx: UnboundedReceiver<Progress>,
        total: u64,
    ) {
        let mut told = Instant::now();
        while let Some(progress) = rx.recv().await {
            let Progress::File { bytes_done, .. } = progress else {
                continue;
            };
            if told.elapsed() >= TOLD {
                told = Instant::now();
                let (running, done) = (&doing.turn.running, size(bytes_done.min(total)));
                self.now(format!("{running} · {done} of {}", size(total)))
                    .await;
            }
        }
    }

    /// What a copy that came to its end did.
    pub(super) async fn tell_of(
        &self,
        whose: &Whose<'_>,
        p: &Preview,
        s: &Summary,
        over: &[OnlyHere],
    ) {
        let (direction, whole) = (p.request.direction, s.failures.is_empty());
        let peer = match direction {
            Direction::Push => whose.to,
            Direction::Pull => whose.from,
        };
        let text = done_sentence(direction, peer, s);
        match whole {
            true => self.core.ui.info(text.clone()),
            false => self.core.ui.warn(text.clone()),
        }
        self.say(text, !whole).await;
        for f in s.failures.iter().take(NAMED) {
            let (path, why) = (line(&f.rel), line(&f.why));
            // Why can name a folder here.
            match &self.run.asker {
                None => self.show(&format!("  {path}: {why}"), true),
                Some(_) => self.say(format!("  {path}: not copied"), true).await,
            }
        }
        let (Whose { from, to }, failed) = (whose, Failed::of(&s.failures));
        let mut changed = taken_lines(p, over, &failed, true);
        changed.extend(brought_back(p, &failed, "brought back"));
        self.name_each(&format!("Went over changes made on {to}:"), changed, true)
            .await;
        let rest = taken_lines(p, &transfer::both_had(p), &failed, true);
        let heading = format!("Gone from {to}, as {from} doesn't have them any more:");
        self.name_each(&heading, rest, false).await;
        self.names_left(whose, p).await;
    }

    /// Names what `p` passes over: for the computer that gets the files these
    /// are no names, or names that it has to keep.
    async fn names_left(&self, whose: &Whose<'_>, p: &Preview) {
        let lines = |of: fn(&FolderPreview) -> &[(String, String)]| {
            let each = p.folders.iter().flat_map(move |f| {
                let all = of(f).iter();
                all.map(move |(rel, why)| format!("{}: {}", path(p, &f.name, rel), line(why)))
            });
            each.collect::<Vec<_>>()
        };
        let to = whose.to;
        self.name_each(&format!("Not copied to {to}:"), lines(|f| &f.skipped), true)
            .await;
        let left = lines(|f| &f.left_in_place);
        self.name_each(&format!("Left in place on {to}:"), left, true)
            .await;
        self.name_each(&format!("Left as it is on {to}:"), programs(p), false)
            .await;
    }
}

/// The files that differ only in what the computer that has them did there:
/// it made them programs, or no programs any more.
fn programs(p: &Preview) -> Vec<String> {
    let mut all = Vec::new();
    for f in &p.folders {
        for c in f.plan.changes.iter().filter(|c| f.is_unticked(c.rel())) {
            if let Change::Update { entry, .. } = c
                && let Kind::File { exec, .. } = entry.kind
            {
                let what = match exec {
                    true => "it isn't executable there any more",
                    false => "it was made executable there",
                };
                all.push(format!("{}: {what}", path(p, &f.name, c.rel())));
            }
        }
    }
    all
}

/// The path of `rel` in `folder`, which is named where the project has several.
fn path(p: &Preview, folder: &str, rel: &str) -> String {
    match p.folders.len() {
        0 | 1 => line(rel),
        _ => line(&format!("{folder}/{rel}")),
    }
}

/// Each of `all` that didn't fail with what became of it, or before the copy
/// is `done`, with what would.
fn taken_lines(p: &Preview, all: &[OnlyHere], failed: &Failed, done: bool) -> Vec<String> {
    let line = |o: OnlyHere| {
        let slash = if o.is_dir { "/" } else { "" };
        let fate = match (o.in_part, o.removed, done) {
            (true, ..) => "some of what was in it may be gone",
            (false, true, true) => "removed",
            (false, false, true) => "replaced",
            (false, true, false) => "would be removed",
            (false, false, false) => "would be replaced",
        };
        format!("{}{slash}: {fate}", path(p, &o.folder, &o.rel))
    };
    let all = transfer::taken(all, failed).into_iter();
    all.map(line).collect()
}

fn brought_back(p: &Preview, failed: &Failed, fate: &str) -> Vec<String> {
    let all = transfer::brought_back(p, failed).into_iter();
    all.map(|(folder, rel)| format!("{}: {fate}", path(p, &folder, &rel)))
        .collect()
}
