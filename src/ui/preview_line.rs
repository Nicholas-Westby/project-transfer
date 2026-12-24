//! The lines of a preview's lists. Each has a box to tick or untick it, or
//! a marker, and a path, which opens its file with a click and offers
//! "Ignore…" while the pointer or the keyboard is on it. A list is one
//! stop for the keyboard (`preview_keys`).

use super::ignore_sheet::Draft;
use super::preview::{Line, Tick};
use super::preview_keys::{At, KEYS, Keys, line_with_it};
use super::preview_row::{Click, Row, TEXT, row};
use super::preview_view::{Lists, Picked};
use super::theme::Palette;
use super::{tour, widgets};
use crate::transfer::Preview;
use crate::viewer::Copies;
use egui::text::LayoutJob;
use egui::{
    Color32, FontId, Id, Rect, RichText, Role, Sense, TextFormat, Ui, UiBuilder, WidgetInfo, pos2,
};

/// A list's lines, and what they are drawn as.
pub(super) struct List<'a> {
    /// What its header calls it.
    pub title: &'a str,
    pub items: &'a [Line],
    /// How many of them are drawn at most.
    pub shown: usize,
    pub color: Color32,
    pub what: Lists<'a>,
}

/// What a line can do in its list.
struct Does<'a> {
    /// The path its box ticks or unticks.
    tick: Option<&'a String>,
    ignorable: bool,
    /// The copies of its file a click on it shows.
    copies: Option<Copies>,
}

impl Does<'_> {
    fn any(&self) -> bool {
        self.tick.is_some() || self.ignorable || self.copies.is_some()
    }
}

impl List<'_> {
    /// The lines it draws.
    fn drawn(&self) -> &[Line] {
        &self.items[..self.items.len().min(self.shown)]
    }

    fn does<'a>(&self, p: &Preview, line: &'a Line) -> Does<'a> {
        // Nothing is picked among what a pattern would leave out.
        let matches = matches!(self.what, Lists::Matches(_));
        Does {
            tick: line.tick_rel.as_ref().filter(|_| !matches),
            ignorable: !matches && !p.request.send_everything && line.ignorable,
            copies: line.copies.filter(|_| !matches),
        }
    }

    /// What screen readers call it: in a batch every project has one.
    fn name(&self) -> String {
        match self.what {
            Lists::Batch(project) => format!("{} in {project}", self.title),
            _ => self.title.to_string(),
        }
    }

    /// Where the lines of `folder` are, for names that tell a path from
    /// the same one elsewhere on the sheet: the folder when the project
    /// has several, and in a batch the project.
    fn place(&self, p: &Preview, folder: usize) -> String {
        let folder = (p.folders.len() > 1).then(|| p.folders[folder].name.as_str());
        match (folder, self.what) {
            (Some(f), Lists::Batch(project)) => format!("{f} of {project}"),
            (None, Lists::Batch(project)) => project.to_string(),
            (Some(f), _) => f.to_string(),
            (None, _) => String::new(),
        }
    }
}

fn line_id(ui: &Ui, line: &Line) -> Id {
    ui.scope_id().with((line.folder, &line.rel))
}

/// A list's lines, under their folder's name when the project has more
/// than one: the paths start inside the folder, as patterns do. Returns
/// what was picked on a line. A list with something to pick is one stop
/// for the keyboard, and a list to screen readers.
pub(super) fn lines(ui: &mut Ui, p: &Preview, list: List<'_>) -> Option<Picked> {
    let acting = |l: &&Line| list.does(p, l).any();
    let count = list.drawn().iter().filter(acting).count();
    if count == 0 {
        return draw(ui, p, &list, None);
    }
    let right = ui.max_rect().right();
    // Its id stays the same from frame to frame, or the keyboard would
    // drop out of it.
    let scope = UiBuilder::new()
        .scope_id(ui.scope_id().with("lines"))
        .sense(Sense::focusable_noninteractive());
    let drawn = ui.scope_builder(scope, |ui| {
        // A line's box and its Ignore… are small targets: 24 points from
        // one line to the next keeps them from crowding each other.
        let row = ui.fonts_mut(|f| f.row_height(&FontId::monospace(TEXT)));
        let gap = &mut ui.spacing_mut().item_spacing.y;
        // Half a point more, so rounding never brings it under.
        *gap = gap.max(24.5 - row);
        let keys = Keys::read(ui, count);
        let picked = draw(ui, p, &list, Some(keys));
        stay_on_the_list(ui);
        picked
    });
    // egui makes a `Ui` a container with no name and no place on screen.
    // Its lines' buttons reach the right edge, past where their text ends.
    let whole = drawn.response.rect.with_max_x(right);
    let named = || WidgetInfo::labeled(Role::List, true, list.name());
    drawn.response.with_new_rect(whole).widget_info(named);
    drawn.inner
}

/// Once the list `ui` is drawn: a line whose control had the keyboard and
/// that is gone, as one ignored is from the next preview, leaves the
/// keyboard on the list, at the line now in its place, not on nothing.
fn stay_on_the_list(ui: &Ui) {
    let key = line_with_it(ui);
    let had: Option<Id> = ui.data(|d| d.get_temp(key));
    let now = ui.memory(|m| m.focused());
    let drawn = |id| ui.ctx().viewport(|v| v.this_pass.widgets.get(id).is_some());
    let Some(now) = now else {
        ui.data_mut(|d| d.remove::<Id>(key));
        return;
    };
    let drawn = drawn(now);
    if had == Some(now) && !drawn {
        ui.memory_mut(|m| m.request_focus(ui.unique_id()));
    } else if drawn && now != ui.unique_id() && super::scroll_reveal::inside(ui, now) {
        ui.data_mut(|d| d.insert_temp(key, now));
    } else {
        ui.data_mut(|d| d.remove::<Id>(key));
    }
}

fn draw(ui: &mut Ui, p: &Preview, list: &List<'_>, keys: Option<Keys>) -> Option<Picked> {
    let pal = Palette::of(ui.ctx());
    let multi = p.folders.len() > 1;
    let (mut folder, mut place) = (None, String::new());
    let (mut picked, mut acting) = (None, 0);
    for line in list.drawn() {
        if folder != Some(line.folder) {
            folder = Some(line.folder);
            place = list.place(p, line.folder);
            if multi {
                let name = &p.folders[line.folder].name;
                ui.label(RichText::new(name).small().strong().color(pal.muted()));
            }
        }
        let id = line_id(ui, line);
        let does = list.does(p, line);
        let job = match does.tick {
            Some(_) if line.tick != Tick::On => path_text(&line.text, pal.muted()),
            Some(_) => path_text(&line.text, pal.ink),
            None => path_line(&line.text, list.color, pal.ink),
        };
        let r = Row {
            job,
            text: &line.text,
            rel: &line.rel,
            place: &place,
            tick: does.tick.map(|_| (line.tick, list.color)),
            ignorable: does.ignorable,
            openable: does.copies.is_some(),
        };
        let at = match keys {
            Some(keys) if does.any() => {
                acting += 1;
                keys.at(acting - 1)
            }
            _ => At::default(),
        };
        if at.current {
            // The keyboard is on the list; this says which line it is at.
            let on = r.main(id).accesskit_id();
            ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                node.set_description(KEYS);
                node.set_active_descendant(on);
            });
        }
        let whole = r.tick.is_some() && r.openable;
        let from = ui.cursor().min;
        let click = row(ui, r, id, at);
        if whole {
            let to = pos2(ui.max_rect().right(), ui.min_rect().bottom());
            tour::mark_at(ui, tour::Target::Lines, Rect::from_min_max(from, to));
        }
        match click {
            Some(Click::Ignore) => {
                let d = Draft::for_path(&line.rel, line.is_dir);
                picked = Some(Picked::Ignore(Box::new(d)));
            }
            Some(Click::Open) => {
                picked = does.copies.map(|copies| Picked::Open {
                    folder: line.folder,
                    rel: line.rel.clone(),
                    copies,
                })
            }
            Some(Click::Tick(on)) => {
                picked = does.tick.map(|rel| Picked::Tick {
                    folder: line.folder,
                    rel: rel.clone(),
                    ticked: on,
                })
            }
            None => {}
        }
    }
    if list.items.len() > list.shown {
        let more = list.items.len() - list.shown;
        widgets::small_muted(ui, format!("And {more} more"));
    }
    picked
}

/// A list line's text in mono, for a line with a box.
fn path_text(text: &str, ink: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(text, 0.0, TextFormat::simple(FontId::monospace(TEXT), ink));
    job
}

/// A list line with its marker in the signal color and the text in mono.
pub(super) fn path_line(text: &str, marker: Color32, ink: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mono = FontId::monospace(TEXT);
    let mut dot = TextFormat::simple(FontId::proportional(8.0), marker);
    dot.valign = egui::Align::Center;
    job.append("●  ", 0.0, dot);
    job.append(text, 0.0, TextFormat::simple(mono, ink));
    job
}
