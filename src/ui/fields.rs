//! A field of one line or more, and what Enter does in one of one line.

use egui::{Event, Key, Margin, Modifiers, Response, RichText, TextEdit, Ui};

/// A text field as close-fitting as egui drew one up to 0.36. Since 0.37 it
/// pads a field like a button and makes it as tall, which the sheets were not
/// laid out for.
///
/// It keeps the keyboard on Enter: egui takes it off a field of one line and
/// gives it to nothing, so the next Tab would start at the top of the window.
pub fn field(ui: &mut Ui, edit: TextEdit<'_>) -> Response {
    let button_height = std::mem::replace(&mut ui.spacing_mut().interact_size.y, 0.0);
    let before = ui.memory(|m| m.focused());
    let r = ui.add(edit.margin(Margin::symmetric(4, 2)));
    ui.spacing_mut().interact_size.y = button_height;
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
