//! The row of a command: its run button, its badges and its script, then
//! what else can be done with it. On one line where all of that fits, and
//! on as many as it takes where it doesn't. The names, the badges and the
//! size of the text decide which, so no fixed width could. Only the script
//! is ever cut short.

use super::{Links, id, known, learn, room_for};
use crate::ui::{links, widgets};
use egui::{Label, Response, RichText, TextWrapMode, Ui, UiBuilder, Vec2};
use std::fmt::Debug;
use std::hash::Hash;

/// How much of a script a line has to show, as enough to tell it by.
const TELLING: f32 = 120.0;

/// This many letters are wider than that in any of the app's fonts.
const START: usize = 40;

/// Less than this is a matter of rounding.
const SLACK: f32 = 0.5;

/// `left`, then `actions` against the right edge of the line `left` ends on,
/// or of one of their own where that has no room for them. `left` is told
/// how much of its last line they take, which `script` leaves free. Its
/// first control, as the button that runs the command is, gets the keyboard
/// from an action that goes with none after it.
pub fn command<L, R>(
    ui: &mut Ui,
    salt: impl Hash + Debug,
    left: impl FnOnce(&mut Ui, f32) -> L,
    actions: impl FnOnce(&mut Links) -> R,
) -> (L, R) {
    let id = id(ui, salt);
    let known = known(ui, id);
    let size = known.unwrap_or(Vec2::ZERO);
    let gap = links::gap(ui);
    let after = if size.x > 0.0 { gap + size.x } else { 0.0 };
    let (l, r, took) = ui
        .horizontal_wrapped(|ui| {
            if known.is_none() {
                ui.set_invisible();
            }
            let first = ui.next_auto_id();
            let l = left(ui, after);
            // The usual space follows what `left` made already.
            let need = after - ui.spacing().item_spacing.x;
            room_for(ui, need.min(ui.max_rect().width()) - SLACK);
            let rest = ui.available_rect_before_wrap();
            // With no line that holds them all they go on to further ones.
            let several = size.x > rest.width() + SLACK;
            // A pass that asks how wide all of this would like to be has
            // no edge to put them against.
            let from = match several || ui.is_sizing_pass() {
                true => rest.min.x,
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
            let r = actions(&mut links);
            links.or(first);
            let used = part.min_rect();
            if used.width() > 0.0 {
                // Past the edge only while nothing says how wide they are.
                let end = used.max.x.min(rest.max.x);
                ui.advance_cursor_after_rect(used.with_max_x(end));
            }
            // Over several lines, how wide they are says nothing of the one
            // line they would like.
            let one = !several || used.height() <= size.y + SLACK;
            (l, r, one.then(|| used.size()))
        })
        .inner;
    if let Some(took) = took {
        learn(ui, id, known, took);
    }
    (l, r)
}

/// A command's script, or what its row says in place of one, as `look`
/// shows it: cut short where its line ends, less `after` for what comes
/// behind it. It goes on to the next line where this one would show too
/// little of it.
pub fn script(ui: &mut Ui, words: &str, look: impl Fn(&str) -> RichText, after: f32) -> Response {
    // A script can be long, and no more than its first line shows.
    let first = words.lines().next().unwrap_or_default();
    let mut start: String = first.chars().take(START).collect();
    if start.len() < words.len() {
        start.push('…');
    }
    let whole = widgets::text_width(ui, look(&start)) + SLACK;
    let least = whole.min(TELLING);
    // Where no line has room for both, what comes behind it gets its own.
    let after = match least + after > ui.max_rect().width() {
        true => 0.0,
        false => after,
    };
    room_for(ui, least + after);
    let room = ui.available_size_before_wrap().x - after;
    ui.scope(|ui| {
        ui.set_max_width(room);
        ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
        ui.label(look(words))
    })
    .inner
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
