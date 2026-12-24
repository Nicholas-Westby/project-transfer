//! A field of one line or more, and what Enter does in one of one line.

use egui::{Event, Key, Margin, Modifiers, Response, RichText, TextEdit, Ui};

/// The room round a field's text, its border included: a field of one line is
/// as high as the button beside it.
const ROOM: Margin = Margin::symmetric(8, 5);

/// A text field. `TextEdit::desired_width` is its whole width, the room at
/// both ends included.
///
/// It keeps the keyboard on Enter: egui takes it off a field of one line and
/// gives it to nothing, so the next Tab would start at the top of the window.
pub fn field(ui: &mut Ui, edit: TextEdit<'_>) -> Response {
    keep_keyboard(ui, edit.margin(ROOM))
}

/// `field` for a title that is changed where it stands: close round its text,
/// so that what is round it stays in its place as the field comes and goes.
pub fn in_place(ui: &mut Ui, edit: TextEdit<'_>) -> Response {
    let button_height = std::mem::replace(&mut ui.spacing_mut().interact_size.y, 0.0);
    let r = keep_keyboard(ui, edit.margin(Margin::symmetric(4, 2)));
    ui.spacing_mut().interact_size.y = button_height;
    r
}

fn keep_keyboard(ui: &mut Ui, edit: TextEdit<'_>) -> Response {
    let before = ui.memory(|m| m.focused());
    let r = ui.add(edit);
    let gone = before == Some(r.id) && !r.has_focus();
    if gone && ui.input(|i| i.key_pressed(Key::Enter)) {
        r.request_focus();
    }
    r
}

/// Whether Enter was just pressed in `r`, a `field` of one line. Neither one
/// held down counts nor the one that brought the keyboard here.
pub fn entered(ui: &Ui, r: &Response) -> bool {
    let enter = |e: &Event| {
        matches!(e, Event::Key { key: Key::Enter, pressed: true, repeat: false, modifiers, .. }
            if modifiers.matches_logically(Modifiers::NONE))
    };
    r.has_focus() && !r.gained_focus() && ui.input(|i| i.events.iter().any(enter))
}

/// Placeholder text for an empty field: "e.g. …". egui draws it in the
/// faint `weak_text_color` the theme sets.
pub fn hint(text: &str) -> RichText {
    RichText::new(format!("e.g. {text}"))
}
