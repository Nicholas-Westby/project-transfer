//! Drawing the preview body: folders, warnings, counts and the lists.

use super::ignore_sheet::Draft;
use super::preview::{self, Groups, group, skipped, warnings};
use super::preview_find;
use super::preview_folders::folder_lines;
use super::preview_keys::{self, KEYS};
use super::preview_line::{List, lines, path_line};
use super::said;
use super::theme::Palette;
use super::tour::{self, Target};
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
    /// Several lines ticked or unticked at once, each its folder's index and
    /// the path its box is of.
    Ticks {
        lines: Vec<(usize, String)>,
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

    /// `tick` for several lines.
    pub fn ticks(p: &Preview, lines: Vec<(usize, String)>, ticked: bool) -> Action {
        let id = |(folder, rel): (usize, String)| (p.folders[folder].folder, rel);
        Action::TickLines {
            project: p.request.project,
            lines: lines.into_iter().map(id).collect(),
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
    /// The same with every list open: its user picks what goes.
    Choosing,
    /// The lines of a preview that a search found, all of them in sight.
    Found,
    /// What a new pattern would leave out: every list open, nothing to pick;
    /// of the project named, when it is one of several.
    Matches(Option<&'a str>),
    /// A project in a batch's preview, by name: as `Preview`, with each
    /// list cut short, as many show at once.
    Batch(&'a str),
}

/// Draws the body of a ready preview: folders, warnings, counts, lists.
/// Returns what was picked in it, if anything.
pub fn show(ui: &mut Ui, p: &Preview, peer: &str, find: &mut String) -> Option<Picked> {
    let pal = Palette::of(ui.ctx());
    folder_lines(ui, p, peer);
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
        tour::mark_at(ui, Target::Counts, ui.min_rect());
        picked = ignore_files(ui, p.request.send_everything);
    });
    ui.add_space(8.0);

    let mut g = group(p, peer);
    if let Some(d) = preview_find::row(ui, p, &mut g, find) {
        picked = Some(d);
    }
    let what = match (find.trim().is_empty(), p.request.only_chosen) {
        (false, _) => Lists::Found,
        (true, true) => Lists::Choosing,
        (true, false) => Lists::Preview,
    };
    if let Some(d) = lists(ui, p, &g, what) {
        picked = Some(d);
    }
    ui.add_space(4.0);
    let there = match p.request.direction {
        Direction::Push => format!("on {peer}"),
        Direction::Pull => "here".to_string(),
    };
    let clicks = match p.request.only_chosen {
        true => "Tick what should go. The rest stays as it is on both computers. Click a file to \
                 see both copies."
            .to_string(),
        false => format!(
            "Untick a line to leave it as it is {there} this time. Click a file to see both \
             copies."
        ),
    };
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
    let matches = matches!(what, Lists::Matches(_));
    let whole = matches!(what, Lists::Preview | Lists::Choosing | Lists::Found);
    let all_open = matches || matches!(what, Lists::Choosing | Lists::Found);
    let shown = if whole { usize::MAX } else { SHOWN_AT_MOST };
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
        ("Added", c.added, &g.added, pal.added, all_open),
        (
            "Timestamp only",
            c.timestamp_only,
            &g.timestamp_only,
            pal.muted(),
            all_open,
        ),
    ]
    .into_iter()
    .zip(unticked_of)
    {
        if items.is_empty() {
            continue;
        }
        let held = preview::held(title, files, items);
        // Which computer loses them, right where they are listed.
        let named = match (title, p.request.direction) {
            ("Removed", Direction::Push) => "Removed there",
            ("Removed", Direction::Pull) => "Removed here",
            _ => title,
        };
        let header = match unticked {
            _ if what == Lists::Found => {
                format!("{named} ({} found)", items.len())
            }
            0 => format!("{named} ({held})"),
            n => format!("{named} ({held}, {n} unticked)"),
        };
        // A batch has a list of each kind for every project.
        let called = match what {
            Lists::Batch(project) | Lists::Matches(Some(project)) => {
                format!("{header} in {project}")
            }
            _ => header.clone(),
        };
        // One that opens for a search is another one than it is without.
        let key = (title, all_open && whole);
        let r = list(ui, key, header, open, |ui| {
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
    if !matches && what != Lists::Found && !skipped.is_empty() {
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
    let links = |ui: &mut Ui| {
        let ignore = !send_everything && widgets::quiet(ui, "Ignore files…", Some(route)).clicked();
        let explain = explain(ui);
        if !send_everything {
            tour::mark_at(ui, Target::Ignore, ui.min_rect());
        }
        explain.or_else(|| ignore.then(|| Picked::Ignore(Box::new(Draft::blank()))))
    };
    // A count that goes on to the next line takes one more id than it did.
    let end = |ui: &mut Ui| rows::at_end(ui, "ignore files", 0.0, links);
    focus::keep(ui, "ignore files", end)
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
    title: impl std::hash::Hash + std::fmt::Debug,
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
