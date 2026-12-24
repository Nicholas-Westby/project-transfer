//! A title that is changed where it stands, the project's and this
//! computer's: a click or Enter on it puts a field there.

use super::command_fields::named;
use super::tips::Tips as _;
use super::widgets;
use crate::plain::MAX_NAME_CHARS;
use egui::{CursorIcon, FontSelection, Id, Key, Label, Response, Sense, TextEdit, Ui};

/// What came of the field in this pass.
pub(super) enum Typed {
    Open,
    /// Enter, or the keyboard or the pointer went on to something else.
    Done {
        enter: bool,
    },
    /// Escape: the title stays as it was.
    Dropped,
}

/// The field called `name`, with what was typed so far in `draft`.
pub(super) fn show(
    ui: &mut Ui,
    name: &str,
    font: impl Into<FontSelection>,
    width: f32,
    draft: &mut String,
) -> Typed {
    let edit = TextEdit::singleline(draft)
        .font(font)
        .char_limit(MAX_NAME_CHARS)
        .desired_width(width);
    let r = widgets::in_place(ui, edit);
    named(&r, name, draft);
    // Only as it opens, or Tab could never leave it.
    if !r.has_focus() && !r.lost_focus() {
        r.request_focus();
    }
    let enter = widgets::entered(ui, &r);
    let escape = ui.input(|i| i.key_pressed(Key::Escape));
    // For `back`, which finds it only if the field is gone by then.
    ui.data_mut(|d| {
        d.remove::<()>(closed(name));
        if enter || escape {
            d.insert_temp(closed(name), ());
        }
    });
    match (escape, enter || r.lost_focus()) {
        (true, _) => Typed::Dropped,
        (false, true) => Typed::Done { enter },
        (false, false) => Typed::Open,
    }
}

/// The title itself while there is no field, with `how` to have one. Where
/// it is cut short the tip starts with the whole of it, which egui's own
/// tooltip shows to a pointer alone.
pub(super) fn title(ui: &mut Ui, text: Label, how: &str) -> Response {
    let whole = text.text().to_owned();
    let text = text.show_tooltip_when_elided(false).sense(Sense::click());
    let r = ui.add(text).on_hover_cursor(CursorIcon::Text);
    let wide = r.intrinsic_size().unwrap_or_default().x;
    match wide > r.rect.width() + 0.5 {
        true => r.tip(format!("{whole}\n{how}")),
        false => r.tip(how),
    }
}

/// Puts the keyboard on the title `r` once a key closed its field `name`:
/// else the next Tab would start at the top of the window.
pub(super) fn back(ui: &Ui, name: &str, r: &Response) {
    if ui.data_mut(|d| d.remove_temp::<()>(closed(name))).is_some() {
        r.request_focus();
    }
}

fn closed(name: &str) -> Id {
    Id::unique(("a key closed a title's field", name))
}
