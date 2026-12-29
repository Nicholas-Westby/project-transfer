//! A batch's preview: what each project's transfer will do, before
//! anything is written, and one confirmation for them all.

use super::dialogs;
use super::focus;
use super::ignore_sheet::Draft;
use super::preview::{self, file_count, group};
use super::preview_folders::folder_lines;
use super::preview_keys;
use super::preview_notes;
use super::preview_view::{self, Lists, Picked, count, small_ticks};
use super::theme::Palette;
use super::transfer_sheet::done_row;
use super::widgets::{self, plural};
use crate::core::{Action, Batch, BatchItem, ItemState};
use crate::model::{Direction, TransferKind};
use crate::transfer::{Counts, Preview};
use crate::viewer::FileAsk;
use egui::{CollapsingHeader, Label, RichText, Ui};

/// What was picked in a batch's preview.
pub(super) enum Pick {
    /// A file to show, as the core is asked for it.
    Open(FileAsk),
    /// The ignore dialog to open, over every project.
    Ignore(Box<Draft>),
    /// A line ticked or unticked, as the core is asked for it.
    Tick(Action),
}

impl Pick {
    /// What was picked in `p`'s lists, as the sheet acts on it.
    fn of(picked: Picked, p: &Preview) -> Pick {
        match picked {
            Picked::Open {
                folder,
                rel,
                copies,
            } => Pick::Open(FileAsk::new(p, folder, &rel, copies)),
            Picked::Ignore(mut d) => {
                // A line belongs to its project. The button next to the
                // batch totals starts out showing all projects.
                if !d.options.is_empty() {
                    d.scope = Some(p.local_id());
                }
                Pick::Ignore(d)
            }
            Picked::Tick {
                folder,
                rel,
                ticked,
            } => Pick::Tick(Picked::tick(p, folder, rel, ticked)),
            Picked::Ticks { lines, ticked } => Pick::Tick(Picked::ticks(p, lines, ticked)),
        }
    }
}

/// The sheet's content. Returns the answer, true to run it, and what was
/// picked in it.
pub(super) fn show(ui: &mut Ui, b: &Batch, peer: &str) -> (Option<bool>, Option<Pick>) {
    dialogs::sheet_title(ui, &title(b, peer));
    super::batch_sheet::flow(ui, b, peer);
    let runs: Vec<&Preview> = b.to_run().map(|(_, p)| p).collect();
    // However long, the buttons stay in the window and the rest scrolls.
    let picked = dialogs::sheet_text(ui, "Previews", |ui| {
        let mut picked = None;
        if runs.is_empty() {
            widgets::muted(ui, nothing(b, peer));
            if let Some(p) = b
                .items
                .iter()
                .filter_map(|i| i.preview.as_deref())
                .find(|p| !p.folders.is_empty())
            {
                picked = preview_view::explain(ui).map(|d| Pick::of(d, p));
            }
        } else {
            picked = totals(ui, &runs);
        }
        ui.add_space(10.0);
        for item in &b.items {
            if let Some(p) = project(ui, item, b.kind, peer) {
                picked = Some(p);
            }
        }
        if !runs.is_empty() {
            ui.add_space(4.0);
            let clicks =
                "Untick a line to leave it as it is this time. Click a file to see both copies.";
            preview_view::hint(ui, clicks);
            // A project with every line unticked is left out when the batch runs.
            if !runs.iter().any(|p| p.does_something()) {
                let what = match b.kind {
                    TransferKind::Push => "push",
                    TransferKind::Pull => "pull",
                    TransferKind::Sync => "sync",
                };
                let note = format!("Every line is unticked, so there is nothing to {what}.");
                ui.label(RichText::new(note).color(Palette::of(ui.ctx()).changed));
            }
        }
        picked
    });
    if runs.is_empty() {
        return (done_row(ui).then_some(true), picked);
    }
    let removes = runs.iter().any(|p| p.counts().removed_files > 0);
    let files: u64 = runs.iter().map(|p| file_count(p)).sum();
    let folders: u64 = runs.iter().map(|p| p.counts().folders).sum();
    let any = runs.iter().any(|p| p.does_something());
    let descriptions = runs.iter().any(|p| p.description);
    let label = confirm_label(b.kind, (files, folders), descriptions, peer);
    (preview_keys::start_row(ui, &label, removes, any), picked)
}

/// "Push 3 projects to Desktop Swift Heron", or "Push 2 of 3 projects…"
/// when some won't run, so the count matches the one shown while running.
pub fn title(b: &Batch, peer: &str) -> String {
    let all = b.items.len() as u64;
    let runs = b.to_run().filter(|(_, p)| p.does_something());
    let n = match runs.count() as u64 {
        runs if runs == 0 || runs == all => plural(all, "project", "projects"),
        runs => format!("{runs} of {all} projects"),
    };
    match b.kind {
        TransferKind::Push => format!("Push {n} to {peer}"),
        TransferKind::Pull => format!("Pull {n} from {peer}"),
        TransferKind::Sync => format!("Sync {n} with {peer}"),
    }
}

/// `files` and `folders` as `preview::changes` takes them.
pub fn confirm_label(
    kind: TransferKind,
    (files, folders): (u64, u64),
    descriptions: bool,
    peer: &str,
) -> String {
    // Only descriptions differ; the transfers still carry them.
    let what = match (files, folders) {
        (0, 0) if descriptions => "the descriptions".to_string(),
        _ => preview::changes(files, folders),
    };
    match kind {
        TransferKind::Push => format!("Push {what} to {peer}"),
        TransferKind::Pull => format!("Pull {what} from {peer}"),
        TransferKind::Sync => format!("Sync {what} with {peer}"),
    }
}

/// Why the batch has nothing to run.
fn nothing(b: &Batch, peer: &str) -> String {
    if b.items
        .iter()
        .all(|i| matches!(i.state, ItemState::LeftOut(_)))
    {
        let done = match b.kind {
            TransferKind::Push => "pushed",
            TransferKind::Pull => "pulled",
            TransferKind::Sync => "synced",
        };
        return format!("None of these projects can be {done}. Each says why below.");
    }
    let all = b.items.iter().filter_map(|i| i.preview.as_deref());
    preview_notes::nothing(b.kind, all, peer)
}

/// What every project to run changes together, as one preview's counts,
/// and "Ignore files…" for them all.
fn totals(ui: &mut Ui, runs: &[&Preview]) -> Option<Pick> {
    let pal = Palette::of(ui.ctx());
    let mut c = Counts::default();
    for p in runs {
        let x = p.counts();
        c.added += x.added;
        c.changed += x.changed;
        c.timestamp_only += x.timestamp_only;
        c.removed_files += x.removed_files;
        c.unticked += x.unticked;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        count(ui, c.added, "added", pal.added);
        count(ui, c.changed, "changed", pal.changed);
        count(ui, c.timestamp_only, "timestamp only", pal.muted());
        count(ui, c.removed_files, "removed", pal.removed);
        if c.unticked > 0 {
            count(ui, c.unticked, "unticked", pal.muted());
        }
        super::tour::mark_at(ui, super::tour::Target::Counts, ui.min_rect());
        // A batch sends everything for every project, or for none.
        let first = runs[0];
        preview_view::ignore_files(ui, first.request.send_everything).map(|d| Pick::of(d, first))
    })
    .inner
}

/// One project: what it changes and anything to check, its lists behind
/// a fold, or why it is left out.
fn project(ui: &mut Ui, item: &BatchItem, kind: TransferKind, peer: &str) -> Option<Pick> {
    let pal = Palette::of(ui.ctx());
    let preview = item.preview.as_deref();
    let mut picked = None;
    ui.push_id(item.project, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&item.name).strong().color(pal.ink));
            match (&item.state, preview) {
                (ItemState::LeftOut(_), _) | (_, None) => {
                    ui.label(RichText::new("Left out").color(pal.changed));
                }
                (_, Some(p)) => {
                    if kind == TransferKind::Sync {
                        let whose = match p.request.direction {
                            Direction::Push => super::side_marks::Whose::Here,
                            Direction::Pull => super::side_marks::Whose::There,
                        };
                        super::side_marks::show(ui, whose);
                        widgets::badge(ui, &way(p.request.direction, peer));
                    }
                    changes(ui, p);
                }
            }
        });
        let small = |ui: &mut Ui, text: &str, color| {
            ui.add(Label::new(small_ticks(text, color)).wrap());
        };
        match (&item.state, preview) {
            (ItemState::LeftOut(why), _) => small(ui, why, pal.muted()),
            (_, Some(p)) => {
                if let Some(choice) = &p.sync {
                    small(ui, &choice.reason(peer), pal.muted());
                }
                for w in preview::warnings(p, peer) {
                    small(ui, &w, pal.changed);
                }
                for l in &p.left_out {
                    small(
                        ui,
                        &format!("Leaves out {}: {}", l.name, l.reason),
                        pal.changed,
                    );
                }
                if p.description {
                    small(ui, &description(p.request.direction, peer), pal.muted());
                }
                if p.files_match() {
                    preview_notes::skipped(ui, p, Lists::Batch(&item.name));
                } else {
                    // Open where work can be lost, as a single preview's
                    // removals and rewrites are; closed, a batch stays short.
                    // By every line, so that a tick opens or closes nothing.
                    let c = p.counts_all_ticked();
                    let rewrites = p.folders.iter().any(|f| !f.over.is_empty());
                    let open = c.removed_files > 0 || c.dest_newer > 0 || rewrites;
                    let header = CollapsingHeader::new(RichText::new("Changes").color(pal.ink))
                        .id_salt(("Changes", open))
                        .default_open(open);
                    let called = format!("Changes in {}", item.name);
                    let r = focus::collapsing(ui, header, |ui| {
                        folder_lines(ui, p, peer);
                        ui.add_space(4.0);
                        let what = Lists::Batch(&item.name);
                        let lists = preview_view::lists(ui, p, &group(p, peer), what);
                        picked = lists.map(|l| Pick::of(l, p));
                    });
                    // Every project in the batch has one.
                    ui.ctx()
                        .accesskit_node_builder(r.header_response.id, |n| n.set_label(called));
                }
            }
            _ => {}
        }
    });
    ui.add_space(10.0);
    picked
}

/// "12 added  3 changed  1 removed", or that there is nothing to do.
fn changes(ui: &mut Ui, p: &Preview) {
    let pal = Palette::of(ui.ctx());
    if p.is_empty() {
        let but = preview_notes::but_skipped([p]);
        widgets::muted(ui, format!("Already matches{but}"));
        return;
    }
    if p.files_match() {
        widgets::muted(ui, "Only the description changes");
        return;
    }
    let c = p.counts();
    for (n, what, color) in [
        (c.added, "added", pal.added),
        (c.changed, "changed", pal.changed),
        (c.timestamp_only, "timestamp only", pal.muted()),
        (c.removed_files, "removed", pal.removed),
        (c.unticked, "unticked", pal.muted()),
    ] {
        if n > 0 {
            ui.label(RichText::new(format!("{n} {what}")).color(color));
        }
    }
    if file_count(p) + c.unticked == 0 {
        widgets::muted(ui, preview::changes(0, c.folders));
    }
}

fn way(d: Direction, peer: &str) -> String {
    match d {
        Direction::Push => format!("Push to {peer}"),
        Direction::Pull => format!("Pull from {peer}"),
    }
}

fn description(d: Direction, peer: &str) -> String {
    match d {
        Direction::Push => format!("Its description on {peer} is replaced with the one here."),
        Direction::Pull => format!("Its description here is replaced with the one on {peer}."),
    }
}
