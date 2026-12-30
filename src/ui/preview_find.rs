//! Over a preview's lists: a field that finds files in them, and what ticks
//! or unticks all that show. With hundreds of changes it is the way to the
//! few that should go.

use super::command_fields::named;
use super::command_search::matches;
use super::file_steps::Steps;
use super::preview::{Groups, Line, Tick, group};
use super::preview_view::Picked;
use super::theme::Palette;
use super::{links, rows, said, widgets};
use crate::plain::caseless;
use crate::transfer::Preview;
use crate::viewer::{FileAsk, FileView};
use egui::{Key, Modifiers, RichText, TextEdit, Ui};
use std::cmp::Ordering;

/// With no more lines than this all of them are in sight.
const FEW: usize = 3;
const WIDE: f32 = 220.0;

impl Groups {
    fn all(&self) -> impl Iterator<Item = &Line> {
        let lists = [
            &self.removed,
            &self.changed,
            &self.added,
            &self.timestamp_only,
        ];
        lists.into_iter().flatten()
    }

    /// Leaves the lines that `query` finds, by what they say or by the name
    /// of their folder.
    fn find(&mut self, p: &Preview, query: &str) {
        let fits = |l: &Line| matches(query, &[&l.text, &p.folders[l.folder].name]);
        for list in [
            &mut self.removed,
            &mut self.changed,
            &mut self.added,
            &mut self.timestamp_only,
        ] {
            list.retain(fits);
        }
    }
}

/// The files beside the one that shows, as the lists of `p` have them, less
/// what `text` doesn't find.
pub(super) fn steps(p: &Preview, peer: &str, text: &str, shows: &FileView) -> Steps {
    let mut g = group(p, peer);
    g.find(p, &caseless(text.trim()));
    let files: Vec<&Line> = g.all().filter(|l| l.copies.is_some()).collect();
    let ask = &shows.ask;
    let is = |l: &&Line| p.folders[l.folder].folder == ask.folder && l.rel == ask.rel;
    Steps::among(
        &files,
        |l| match is(l) {
            true => Ordering::Equal,
            false => Ordering::Less,
        },
        |l| Some(FileAsk::new(p, l.folder, &l.rel, l.copies?)),
    )
}

/// The row over the lists of `p`, which leaves in `g` the lines that
/// `text` finds. Returns the lines it ticks or unticks.
pub(super) fn row(ui: &mut Ui, p: &Preview, g: &mut Groups, text: &mut String) -> Option<Picked> {
    if g.all().count() <= FEW && text.is_empty() {
        return None;
    }
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        field(ui, text);
        let query = caseless(text.trim());
        g.find(p, &query);
        let is = |tick: Tick| g.all().any(|l| l.tick_rel.is_some() && l.tick == tick);
        // One that its folder keeps out is ticked with the folder's line.
        let (off, on) = (is(Tick::Off) || is(Tick::Under), is(Tick::On));
        let (tick, untick) = match query.is_empty() {
            true => ("Tick all", "Untick all"),
            false => ("Tick found", "Untick found"),
        };
        links::room(ui);
        let route = Palette::of(ui.ctx()).route;
        let gap = links::gap(ui);
        ui.spacing_mut().item_spacing.x = gap;
        let mut links = rows::Links::new(ui);
        let tick = links.link(off, tick, tick, Some(route));
        let untick = links.link(on, untick, untick, Some(route));
        if let Some(tick) = &tick {
            links.or(tick.id);
        }
        let clicked = |r: Option<egui::Response>| r.is_some_and(|r| r.clicked());
        let ticked = match (clicked(tick), clicked(untick)) {
            (true, _) => true,
            (_, true) => false,
            _ => return,
        };
        let lines = g
            .all()
            .filter_map(|l| Some((l.folder, l.tick_rel.clone()?)));
        picked = Some(Picked::Ticks {
            lines: lines.collect(),
            ticked,
        });
    });
    if g.all().next().is_none() {
        let muted = Palette::of(ui.ctx()).muted();
        let none = "No files match. Try other words or clear the search.";
        let r = ui.label(RichText::new(none).color(muted));
        said::polite(ui, &r);
    }
    ui.add_space(4.0);
    picked
}

fn field(ui: &mut Ui, text: &mut String) {
    const LABEL: &str = "Find files";
    let id = ui.scope_id().with("find files");
    // egui takes the keyboard off a field on Escape before it is drawn. The
    // first press clears the field, wherever in the sheet the keyboard is, so
    // that the ticks made with the search stay. One in a sheet over this one
    // is that sheet's.
    let ours = ui.memory(|m| m.top_modal_layer().is_none_or(|top| top == ui.layer_id()));
    if ours && !text.is_empty() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        text.clear();
        ui.memory_mut(|m| m.request_focus(id));
    }
    let hint = RichText::new(LABEL).color(Palette::of(ui.ctx()).muted());
    let edit = TextEdit::singleline(text)
        .id(id)
        .hint_text(hint)
        .desired_width(WIDE.min(ui.available_width() - 12.0));
    let r = widgets::field(ui, edit);
    named(&r, LABEL, text);
    if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
        r.request_focus();
    }
}
