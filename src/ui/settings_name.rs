//! This computer's name in Settings: its field, and whether the name in
//! it holds up saving.

use super::command_fields::named;
use super::{said, widgets};
use crate::model::InstanceSettings;
use egui::{TextEdit, Ui};

/// The field, with what is wrong with the name in it under it: a refusal
/// that came once the sheet had closed would leave no field to put it
/// right in.
pub(super) fn field(ui: &mut Ui, name: &mut String) {
    widgets::muted(ui, "Name");
    let r = widgets::field(ui, TextEdit::singleline(name).desired_width(320.0));
    named(&r, "Name of this computer", name);
    let why = match name.trim().is_empty() {
        true => Some("Enter a name for this computer.".to_string()),
        false => crate::plain::refused(name.trim()),
    };
    if let Some(why) = why {
        let error = widgets::error_text(ui, &why);
        said::error_of(ui, &r, &error);
    }
    widgets::small_muted(ui, "Other computers see this name.");
}

/// Whether the name as typed holds up saving. The name this computer has
/// already is its user's to keep, whatever a newer version makes of it:
/// the field says what is wrong with it, and saving leaves it as it is.
pub(super) fn holds_up(name: &str, me: &InstanceSettings) -> bool {
    let name = name.trim();
    name.is_empty() || (name != me.name && crate::plain::refused(name).is_some())
}
