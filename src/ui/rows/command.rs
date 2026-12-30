//! The row of a command: its run button, its badges and its script, then
//! what else can be done with it. On one line where all of that fits, and
//! on as many as it takes where it doesn't. The names, the badges and the
//! size of the text decide which, so no fixed width could. Only the script
//! is ever cut short. What a run brings has its room before the first one,
//! as far as the lines go, so that no run moves what is under the row.

use super::links::Kept;
use super::{Links, again, id, known, learn, room_for};
use crate::ui::{links, widgets};
use egui::{Label, Rect, Response, RichText, Sense, TextWrapMode, Ui, UiBuilder, Vec2, vec2};
use std::fmt::Debug;
use std::hash::Hash;

/// How much of a script a line has to show, as enough to tell it by. A run
/// may take that too, rather than another line.
const TELLING: f32 = 120.0;

/// With less room than this, nothing of a script shows.
const NOTHING: f32 = 24.0;

/// This many letters are wider than that in any of the app's fonts.
const START: usize = 40;

/// Less than this is a matter of rounding.
const SLACK: f32 = 0.5;

/// egui may draw a text that is cut short up to this much past its room,
/// and what comes after it would have as much more.
pub(super) const ROUNDED: f32 = 1.0;

/// What stands behind a script at the end of its row.
#[derive(Default)]
pub struct Behind {
    /// How much of the line it takes, with what is kept for a run.
    takes: f32,
    kept: Kept,
    /// How far the script goes on into the part that is empty.
    over: f32,
}

/// `left`, then `actions` against the right edge of the line `left` ends on,
/// or of one of their own where that has no room for them. `left` is told
/// what stands behind it, for which `script` leaves the room. Its first
/// control, as the button that runs the command is, gets the keyboard from
/// an action that goes with none after it.
pub fn command<L, R>(
    ui: &mut Ui,
    salt: impl Hash + Debug,
    left: impl FnOnce(&mut Ui, &mut Behind) -> L,
    actions: impl FnOnce(&mut Links) -> R,
) -> (L, R) {
    let id = id(ui, salt);
    let known = known(ui, id);
    let size = known.unwrap_or(Vec2::ZERO);
    let gap = links::gap(ui);
    let of_run = id.with("the room of a run");
    let mut after = Behind {
        takes: if size.x > 0.0 { gap + size.x } else { 0.0 },
        kept: ui.data(|d| d.get_temp(of_run)).unwrap_or_default(),
        over: 0.0,
    };
    let (l, r, took, kept) = ui
        .horizontal_wrapped(|ui| {
            if known.is_none() {
                ui.set_invisible();
            }
            let first = ui.next_auto_id();
            let l = left(ui, &mut after);
            // The usual space follows what `left` made already.
            let need = after.takes - ui.spacing().item_spacing.x;
            let need = need.min(ui.max_rect().width()) - after.over;
            room_for(ui, need - SLACK);
            let mut rest = ui.available_rect_before_wrap();
            // Not where the space after a script ends that fills its line.
            rest.max.x = ui.max_rect().max.x;
            // With no line that holds them all they go on to further ones.
            let several = size.x > (rest.width() + after.over).max(0.0) + SLACK;
            // A pass that asks how wide all of this would like to be has
            // no edge to put them against.
            let from = match several || ui.is_sizing_pass() {
                true => rest.min.x - after.over,
                false => rest.max.x - size.x,
            };
            let mut part = ui.new_child(
                // An ID of its own keeps the keyboard on one of them as the
                // badges before them come and go.
                UiBuilder::new()
                    .scope_id(id.with("actions"))
                    .max_rect(rest.with_min_x(from))
                    .layout(super::row().with_main_wrap(several)),
            );
            part.spacing_mut().item_spacing.x = gap;
            let mut links = Links::new(&mut part);
            links.others = size.x - after.kept.words - gap;
            let r = actions(&mut links);
            let (kept, on_one) = (links.kept, links.on_one_line());
            links.or(first);
            let used = part.min_rect();
            if used.width() > 0.0 {
                // Past the edge only while nothing says how wide they are.
                let end = used.max.x.min(rest.max.x);
                ui.advance_cursor_after_rect(used.with_max_x(end));
            }
            // Over several lines, how wide they are says nothing of the one
            // line they would like.
            let took = match several && used.height() > size.y + SLACK {
                true => on_one.map(|wide| vec2(wide, size.y)),
                false => Some(used.size()),
            };
            (l, r, took, kept)
        })
        .inner;
    if kept != after.kept {
        ui.data_mut(|d| d.insert_temp(of_run, kept));
        if ui.is_visible() {
            again(ui.ctx(), "a run came to a row or went");
        }
    }
    if let Some(took) = took {
        learn(ui, id, known, took);
    }
    (l, r)
}

/// A command's script, or what its row says in place of one, as `look`
/// shows it: cut short where its line ends, less `note` for a word of the
/// row that follows it and the room of what is `behind`. It goes on to the
/// next line where this one would show too little of it, or has no room for
/// what a run brings. The script has that room until then, and gives way to
/// a run rather than make the row a line taller.
pub fn script(
    ui: &mut Ui,
    words: &str,
    look: impl Fn(&str) -> RichText,
    note: f32,
    behind: &mut Behind,
) -> Response {
    // A script can be long, and no more than its first line shows.
    let first = words.lines().next().unwrap_or_default();
    let mut start: String = first.chars().take(START).collect();
    if start.len() < words.len() {
        start.push('…');
    }
    let whole = widgets::text_width(ui, look(&start)) + SLACK;
    let least = whole.min(TELLING);
    let after = note + behind.takes;
    let kept = behind.kept;
    let need = after.max(least + after - kept.all);
    let line = ui.max_rect().width();
    let (need, after, empty) = match need > line {
        false => (need, after, kept.empty),
        // No line has room for both. It has the one that a run's words go
        // on, up to what else is there.
        true if note == 0.0 && kept.all > 0.0 => {
            let past = line + ui.spacing().item_spacing.x;
            (line, past, kept.empty.min(past - ROUNDED))
        }
        // What comes behind it gets a line of its own.
        true => (least, 0.0, 0.0),
    };
    room_for(ui, need);
    let own = ui.available_size_before_wrap().x - after;
    let room = own + empty;
    if room < whole.min(NOTHING) {
        // It takes no place, or the gap before it would widen a full line.
        let id = ui.scope_id().with("no room for the script");
        let none = Rect::from_min_size(ui.max_rect().min, Vec2::ZERO);
        return ui.interact(none, id, Sense::hover());
    }
    let r = ui.scope(|ui| {
        ui.set_max_width(room);
        ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
        ui.label(look(words))
    });
    behind.over = (r.response.rect.width() - own).clamp(0.0, empty);
    r.inner
}

/// A word or two after the script, such as where a command was made. With
/// no line for all that stands behind them, they have the one that a run's
/// words go on, and give way to those as a script does.
pub fn note(ui: &mut Ui, text: RichText, behind: &mut Behind) {
    let (wide, line) = (widgets::text_width(ui, text.clone()), ui.max_rect().width());
    if behind.takes <= line || wide > behind.kept.words {
        words(ui, text);
        return;
    }
    room_for(ui, line);
    if behind.kept.empty > 0.0 {
        let r = ui.add(Label::new(text).extend());
        behind.over = r.rect.width() + ui.spacing().item_spacing.x;
    }
}

/// Other words of a row: whole on the next line where this one has no room
/// for them, and on several only where no line has.
pub fn words(ui: &mut Ui, text: RichText) -> Response {
    let (wide, line) = (widgets::text_width(ui, text.clone()), ui.max_rect().width());
    room_for(ui, wide.min(line));
    if wide <= line {
        return ui.add(Label::new(text).extend());
    }
    let r = ui.add(Label::new(text).wrap());
    // Its last line is as low as its text, and a button on it would stick out.
    ui.end_row();
    r
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
