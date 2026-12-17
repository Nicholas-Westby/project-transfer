//! Drawing the preview body: folders, warnings, counts and the lists.

use super::ignore_sheet::Draft;
use super::preview::{Groups, group, skipped, warnings};
use super::preview_keys::{self, KEYS};
use super::preview_line::{List, lines, path_line};
use super::said;
use super::theme::Palette;
use super::widgets::{self, plural};
use super::{focus, rows};
use crate::core::Action;
use crate::model::Direction;
use crate::transfer::Preview;
use crate::viewer::Copies;
use egui::text::LayoutJob;
use egui::{CollapsingHeader, Color32, FontId, RichText, TextFormat, Ui};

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
    /// A line's box: its folder's index, the path it ticks or unticks, and
    /// whether it is now ticked.
    Tick {
        folder: usize,
        rel: String,
        ticked: bool,
    },
}

impl Picked {
    /// What unticking or ticking a line of `p` asks of the core.
    pub fn tick(p: &Preview, folder: usize, rel: String, ticked: bool) -> Action {
        Action::Tick {
            project: p.request.project,
            folder: p.folders[folder].folder,
            rel,
            ticked,
        }
    }
}

/// What `lists` shows them for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lists<'a> {
    /// One transfer's preview: a line opens its file or ignores it, and
    /// its box ticks or unticks it.
    Preview,
    /// What a new pattern would leave out: every list open, nothing to pick;
    /// of the project named, when it is one of several.
    Matches(Option<&'a str>),
    /// A project in a batch's preview, by name: as `Preview`, with each
    /// list cut short, as many show at once.
    Batch(&'a str),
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
    // Zoomed in, or in a narrow window, the counts take two lines.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        count(ui, c.added, "added", pal.added);
        count(ui, c.changed, "changed", pal.changed);
        count(ui, c.timestamp_only, "timestamp only", pal.muted());
        count(ui, c.removed_files, "removed", pal.removed);
        if c.unticked > 0 {
            count(ui, c.unticked, "unticked", pal.muted());
        }
        picked = ignore_files(ui, p.request.send_everything);
    });
    ui.add_space(8.0);

    if let Some(d) = lists(ui, p, &group(p, peer), Lists::Preview) {
        picked = Some(d);
    }
    ui.add_space(4.0);
    let there = match p.request.direction {
        Direction::Push => format!("on {peer}"),
        Direction::Pull => "here".to_string(),
    };
    let clicks = format!(
        "Untick a line to leave it as it is {there} this time. Click a file to see both copies."
    );
    hint(ui, &clicks);
    picked
}

/// Under the lists: what a click does, or, while a list has the keyboard,
/// what its keys do.
pub(super) fn hint(ui: &mut Ui, clicks: &str) {
    let keys = preview_keys::in_use(ui.ctx());
    widgets::small_muted(ui, if keys { KEYS } else { clicks });
}

/// The preview's lists. Deletions and rewrites open by default: they are
/// what can lose work. For `Lists::Matches` they list what a new pattern
/// would leave out instead: all open, and nothing to open, ignore or skip.
pub fn lists(ui: &mut Ui, p: &Preview, g: &Groups, what: Lists<'_>) -> Option<Picked> {
    let pal = Palette::of(ui.ctx());
    let (c, all) = (p.counts(), p.counts_all_ticked());
    let (preview, matches) = (what == Lists::Preview, matches!(what, Lists::Matches(_)));
    let shown = if preview { usize::MAX } else { SHOWN_AT_MOST };
    let mut picked = None;
    let unticked_of = [
        all.removed_files - c.removed_files,
        all.changed - c.changed,
        all.added - c.added,
        all.timestamp_only - c.timestamp_only,
    ];
    for ((title, files, items, color, open), unticked) in [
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
    ]
    .into_iter()
    .zip(unticked_of)
    {
        if items.is_empty() {
            continue;
        }
        let header = match unticked {
            0 => format!("{title} ({})", plural(files, "file", "files")),
            n => format!("{title} ({}, {n} unticked)", plural(files, "file", "files")),
        };
        // A batch has a list of each kind for every project.
        let called = match what {
            Lists::Batch(project) | Lists::Matches(Some(project)) => {
                format!("{header} in {project}")
            }
            _ => header.clone(),
        };
        let r = list(ui, title, header, open, |ui| {
            let list = List {
                title,
                items,
                shown,
                color,
                what,
            };
            if let Some(pick) = lines(ui, p, list) {
                picked = Some(pick);
            }
        });
        ui.ctx()
            .accesskit_node_builder(r.header_response.id, |n| n.set_label(called));
    }
    let skipped = skipped(p);
    if !matches && !skipped.is_empty() {
        let header = format!(
            "Skipped ({})",
            plural(skipped.len() as u64, "file", "files")
        );
        list(ui, "Skipped", header, true, |ui| {
            for s in &skipped {
                let r = ui.label(path_line(s, pal.changed, pal.ink));
                said::label(&r, s);
            }
        });
    }
    picked
}

/// "Ignore files…" at the end of a row of counts. Sending everything skips
/// the list, so adding to it changes nothing.
pub(super) fn ignore_files(ui: &mut Ui, send_everything: bool) -> Option<Picked> {
    let route = Palette::of(ui.ctx()).route;
    // On a line of its own when the counts leave no room for it.
    let rest = ui.available_rect_before_wrap().width();
    if rows::width(ui, "ignore files").is_some_and(|w| w > rest) {
        ui.end_row();
    }
    rows::at_end(ui, "ignore files", 0.0, |ui| {
        let ignore = !send_everything && widgets::quiet(ui, "Ignore files…", Some(route)).clicked();
        explain(ui).or_else(|| ignore.then(|| Picked::Ignore(Box::new(Draft::blank()))))
    })
}

pub(super) fn explain(ui: &mut Ui) -> Option<Picked> {
    let route = Palette::of(ui.ctx()).route;
    widgets::quiet(ui, "Explain a path…", Some(route))
        .clicked()
        .then(|| {
            let mut draft = Draft::blank();
            draft.explain = Some(Default::default());
            Picked::Ignore(Box::new(draft))
        })
}

pub(super) fn count(ui: &mut Ui, n: u64, what: &str, color: Color32) {
    let color = if n == 0 {
        Palette::of(ui.ctx()).muted()
    } else {
        color
    };
    ui.label(RichText::new(format!("{n} {what}")).strong().color(color));
}

/// One collapsible list, which keeps its state by `title`; its header
/// counts files, as the counts row does.
fn list(
    ui: &mut Ui,
    title: &str,
    header: String,
    open: bool,
    add: impl FnOnce(&mut Ui),
) -> egui::CollapsingResponse<()> {
    let pal = Palette::of(ui.ctx());
    let header = CollapsingHeader::new(RichText::new(header).color(pal.ink))
        .id_salt(title)
        .default_open(open);
    focus::collapsing(ui, header, add)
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
            let to = ui.label(RichText::new("→").color(pal.muted()));
            said::label(&to, "to");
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
