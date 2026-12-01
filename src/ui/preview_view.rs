//! Drawing the preview body: folders, warnings, counts and the lists.

use super::ignore_sheet::Draft;
use super::preview::{Groups, Line, group, skipped, warnings};
use super::preview_line::{Click, path_line, row};
use super::theme::Palette;
use super::widgets::{self, plural};
use crate::transfer::Preview;
use crate::viewer::Copies;
use egui::text::LayoutJob;
use egui::{Align, CollapsingHeader, Color32, FontId, Layout, RichText, TextFormat, Ui};

/// Lines each list of matches shows, drawn again with each key while a
/// pattern is typed, and of a batch's projects, many lists at once:
/// drawing more would slow every frame.
const SHOWN_AT_MOST: usize = 200;

/// What was picked in a preview's lists.
#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    /// "Ignore…" on a line, or "Ignore files…": the dialog to open.
    Ignore(Box<Draft>),
    /// A file's line, to show the file: its folder's index in
    /// `Preview::folders`, its path, and which copies it is about.
    Open {
        folder: usize,
        rel: String,
        copies: Copies,
    },
}

/// What `lists` shows them for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lists {
    /// One transfer's preview: a line opens its file or ignores it.
    Preview,
    /// What a new pattern would leave out: every list open, nothing to pick.
    Matches,
    /// A project in a batch's preview: as `Preview`, with each list cut
    /// short, as many show at once.
    Batch,
}

/// Draws the body of a ready preview: folders, warnings, counts, lists.
/// Returns what was picked in it, if anything.
pub fn show(ui: &mut Ui, p: &Preview, peer: &str) -> Option<Picked> {
    let pal = Palette::of(ui.ctx());
    folder_lines(ui, p);
    let warnings = warnings(p, peer);
    if !warnings.is_empty() {
        ui.add_space(8.0);
        for w in &warnings {
            ui.add(egui::Label::new(ticks(w, pal.changed)).wrap());
        }
    }

    let c = p.counts();
    let mut picked = None;
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        count(ui, c.added, "added", pal.added);
        count(ui, c.changed, "changed", pal.changed);
        count(ui, c.timestamp_only, "timestamp only", pal.muted());
        count(ui, c.removed_files, "removed", pal.removed);
        picked = ignore_files(ui, p.request.send_everything);
    });
    ui.add_space(8.0);

    egui::ScrollArea::vertical()
        .max_height(ui.ctx().content_rect().height() * 0.42)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if let Some(d) = lists(ui, p, &group(p, peer), Lists::Preview) {
                picked = Some(d);
            }
        });
    picked
}

/// The preview's lists. Deletions and rewrites open by default: they are
/// what can lose work. For `Lists::Matches` they list what a new pattern
/// would leave out instead: all open, and nothing to open, ignore or skip.
pub fn lists(ui: &mut Ui, p: &Preview, g: &Groups, what: Lists) -> Option<Picked> {
    let pal = Palette::of(ui.ctx());
    let c = p.counts();
    let (preview, matches) = (what == Lists::Preview, what == Lists::Matches);
    let shown = if preview { usize::MAX } else { SHOWN_AT_MOST };
    let ignorable = !matches && !p.request.send_everything;
    let openable = !matches;
    let mut picked = None;
    for (title, files, items, color, open) in [
        ("Removed", c.removed_files, &g.removed, pal.removed, true),
        ("Changed", c.changed, &g.changed, pal.changed, true),
        ("Added", c.added, &g.added, pal.added, matches),
        (
            "Timestamp only",
            c.timestamp_only,
            &g.timestamp_only,
            pal.muted(),
            matches,
        ),
    ] {
        if items.is_empty() {
            continue;
        }
        list(ui, title, files, open, |ui| {
            if let Some(pick) = lines(ui, p, items, shown, color, ignorable, openable) {
                picked = Some(pick);
            }
        });
    }
    let skipped = skipped(p);
    if !matches && !skipped.is_empty() {
        list(ui, "Skipped", skipped.len() as u64, true, |ui| {
            for s in &skipped {
                ui.label(path_line(s, pal.changed, pal.ink));
            }
        });
    }
    picked
}

/// "Ignore files…" at the end of a row of counts. Sending everything skips
/// the list, so adding to it changes nothing.
pub(super) fn ignore_files(ui: &mut Ui, send_everything: bool) -> Option<Picked> {
    if send_everything {
        return None;
    }
    let route = Palette::of(ui.ctx()).route;
    let r = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        widgets::quiet(ui, "Ignore files…", Some(route))
    });
    r.inner
        .clicked()
        .then(|| Picked::Ignore(Box::new(Draft::blank())))
}

pub(super) fn count(ui: &mut Ui, n: u64, what: &str, color: Color32) {
    let color = if n == 0 {
        Palette::of(ui.ctx()).muted()
    } else {
        color
    };
    ui.label(RichText::new(format!("{n} {what}")).strong().color(color));
}

/// One collapsible list; its header counts files, as the counts row does.
fn list(ui: &mut Ui, title: &str, files: u64, open: bool, add: impl FnOnce(&mut Ui)) {
    let pal = Palette::of(ui.ctx());
    let header = format!("{title} ({})", plural(files, "file", "files"));
    CollapsingHeader::new(RichText::new(header).color(pal.ink))
        .id_salt(title)
        .default_open(open)
        .show(ui, add);
}

/// A list's first `shown` lines, under their folder's name when the
/// project has more than one: the paths start inside the folder, as
/// patterns do. Returns what was picked on a line.
fn lines(
    ui: &mut Ui,
    p: &Preview,
    items: &[Line],
    shown: usize,
    color: Color32,
    ignorable: bool,
    openable: bool,
) -> Option<Picked> {
    let pal = Palette::of(ui.ctx());
    let multi = p.folders.len() > 1;
    let mut folder = None;
    let mut picked = None;
    for line in items.iter().take(shown) {
        if multi && folder != Some(line.folder) {
            folder = Some(line.folder);
            let name = &p.folders[line.folder].name;
            ui.label(RichText::new(name).small().strong().color(pal.muted()));
        }
        let id = ui.id().with((line.folder, &line.rel));
        let copies = line.copies.filter(|_| openable);
        let job = path_line(&line.text, color, pal.ink);
        match row(ui, job, id, ignorable && line.ignorable, copies.is_some()) {
            Some(Click::Ignore) => {
                let d = Draft::for_path(&line.rel, line.is_dir);
                picked = Some(Picked::Ignore(Box::new(d)));
            }
            Some(Click::Open) => {
                picked = copies.map(|copies| Picked::Open {
                    folder: line.folder,
                    rel: line.rel.clone(),
                    copies,
                })
            }
            None => {}
        }
    }
    if items.len() > shown {
        widgets::small_muted(ui, format!("And {} more", items.len() - shown));
    }
    picked
}

/// Body text with `backticked` names set in mono, as the core writes them.
pub fn ticks(text: &str, color: Color32) -> LayoutJob {
    sized_ticks(text, color, 14.0)
}

/// `ticks` for small print.
pub fn small_ticks(text: &str, color: Color32) -> LayoutJob {
    sized_ticks(text, color, 12.0)
}

fn sized_ticks(text: &str, color: Color32, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (i, part) in text.split('`').enumerate() {
        let font = if i % 2 == 1 {
            FontId::monospace(size - 1.0)
        } else {
            FontId::proportional(size)
        };
        let mut f = TextFormat::simple(font, color);
        f.valign = egui::Align::Center;
        job.append(part, 0.0, f);
    }
    job
}

/// Which folders a preview compares, each as name, source and destination,
/// so even "nothing to do" says which copies matched.
pub fn folder_lines(ui: &mut Ui, p: &Preview) {
    let pal = Palette::of(ui.ctx());
    for f in &p.folders {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&f.name).strong().color(pal.ink));
            ui.label(widgets::mono(&f.source_path).color(pal.muted()));
            ui.label(RichText::new("→").color(pal.muted()));
            ui.label(widgets::mono(&f.dest_path).color(pal.muted()));
        });
        if f.dest_will_be_created {
            widgets::small_muted(ui, format!("{} will be created.", f.dest_path));
        }
    }
    for l in &p.left_out {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&l.name).strong().color(pal.ink));
            ui.label(RichText::new("Left out.").color(pal.changed));
            ui.add(egui::Label::new(ticks(&l.reason, pal.muted())).wrap());
        });
    }
}
