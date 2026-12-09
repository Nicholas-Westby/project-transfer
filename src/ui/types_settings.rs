//! The part of Settings that lists the types of input made on this
//! computer and what the app's own types take. Adding or changing one
//! opens its editor as a sheet over Settings.

use super::preview_view::small_ticks;
use super::theme::Palette;
use super::type_editor::{self, Done, TypeDraft};
use super::{links, widgets};
use crate::input_types::{BUILTINS, CustomType, InputType, MAX_CUSTOM_TYPES, TEXT};
use egui::{CollapsingHeader, Label, RichText, Ui, WidgetInfo, WidgetType};

/// The types as the settings sheet has them, with the one being edited.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Types {
    pub list: Vec<CustomType>,
    pub editing: Option<TypeDraft>,
    /// Scroll back to this part once: an editor just closed over it.
    pub reveal: bool,
}

impl Types {
    pub fn of(list: &[CustomType]) -> Types {
        Types {
            list: list.to_vec(),
            editing: None,
            reveal: false,
        }
    }

    /// Shows the open editor in place of Settings, and does to the list
    /// what its buttons ask. False when no editor is open.
    pub(super) fn edit(&mut self, ui: &Ui) -> bool {
        let Some(mut d) = self.editing.take() else {
            return false;
        };
        match type_editor::sheet(ui, &mut d, &self.list) {
            Some(Done::Cancel) => self.reveal = true,
            Some(Done::Keep) => match d.finished(&self.list) {
                Some(t) => {
                    match self.list.iter_mut().find(|o| o.id == t.id) {
                        Some(old) => *old = t,
                        None => self.list.push(t),
                    }
                    self.reveal = true;
                }
                // Something is left to fix, which the editor now says.
                None => self.editing = Some(d),
            },
            None => self.editing = Some(d),
        }
        true
    }
}

/// `saved` are the types as the settings hold them, for saying when the
/// list here has moved on from them.
pub(super) fn section(ui: &mut Ui, types: &mut Types, saved: &[CustomType]) {
    let pal = Palette::of(ui.ctx());
    ui.add_space(16.0);
    let title = widgets::section(ui, "Input types");
    if std::mem::take(&mut types.reveal) {
        title.scroll_to_me(Some(egui::Align::Min));
    }
    widgets::small_muted(
        ui,
        "A command's input can be held to a type: a value that doesn't fit stops the run, \
         wherever it is run from. Choose an input's type where you edit its command. Make a \
         type of your own here when none of the app's fits.",
    );
    ui.add_space(4.0);
    let mut asked = None;
    for t in types.list.clone() {
        ui.horizontal(|ui| {
            ui.label(RichText::new(&t.name).color(pal.ink));
            links::room(ui);
            let edit = widgets::quiet(ui, "Edit", Some(pal.route));
            let name = format!("Edit the type {}", t.name);
            edit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &name));
            if edit.clicked() {
                asked = Some((t.id, false));
            }
            links::room(ui);
            let remove = widgets::quiet(ui, "Remove", Some(pal.removed));
            let name = format!("Remove the type {}", t.name);
            remove.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &name));
            if remove.clicked() {
                asked = Some((t.id, true));
            }
        });
        let about = InputType::Custom(t).described();
        ui.add(Label::new(small_ticks(&about, pal.muted())).wrap());
        ui.add_space(4.0);
    }
    match asked {
        Some((id, true)) => types.list.retain(|t| t.id != id),
        Some((id, false)) => {
            types.editing = types.list.iter().find(|t| t.id == id).map(TypeDraft::of);
        }
        None => {}
    }
    let full = types.list.len() >= MAX_CUSTOM_TYPES;
    if ui
        .add_enabled(!full, egui::Button::new("Add a type"))
        .clicked()
    {
        types.editing = Some(TypeDraft::new());
    }
    if full {
        let most = format!("{MAX_CUSTOM_TYPES} types is the most. Remove one to add another.");
        widgets::small_muted(ui, most);
    }
    if types.list != saved {
        // An editor's own button only brings a type this far.
        let text = "Not saved yet. Save settings to keep the changes to these types.";
        ui.label(RichText::new(text).small().color(pal.changed));
    }
    if !types.list.is_empty() || !saved.is_empty() {
        widgets::small_muted(
            ui,
            "Saving a changed type changes it in every command on this computer that uses \
             it. A type removed here stays in the commands that use it until another is \
             chosen for them.",
        );
    }
    ui.add_space(4.0);
    own_types(ui);
}

/// What each of the app's own types takes, with values that fit it and
/// values that don't, for looking up without opening a command.
fn own_types(ui: &mut Ui) {
    let pal = Palette::of(ui.ctx());
    CollapsingHeader::new(RichText::new("The app's own types").color(pal.ink))
        .id_salt("own input types")
        .show(ui, |ui| {
            for b in BUILTINS.iter().filter(|b| b.id != TEXT) {
                ui.label(RichText::new(b.name).color(pal.ink));
                let about = InputType::builtin(b.id).described();
                ui.add(Label::new(small_ticks(&about, pal.muted())).wrap());
                ui.add_space(4.0);
            }
        });
}
