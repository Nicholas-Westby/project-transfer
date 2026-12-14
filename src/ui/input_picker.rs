//! Where a command's editor lists the inputs its text asks for, each with
//! the type its value must be: any text, unless another is picked.

use super::preview_view::small_ticks;
use super::theme::Palette;
use super::{menu, widgets};
use crate::command_inputs::{self, Input};
use crate::command_text::CommandText;
use crate::input_types::{self, BUILTINS, CustomType, InputType, TEXT, TypedInput};
use egui::{Atom, Button, IdSalt, Label, RichText, Role, Ui, Vec2, WidgetInfo};

/// The side of the triangle that marks a button as opening a menu.
const CHEVRON: f32 = 7.0;

/// Each input of the command with its type to choose, and under a type
/// that holds values to something, what fits it and what doesn't.
pub(super) fn typed_inputs(ui: &mut Ui, text: &mut CommandText, custom: &[CustomType]) {
    let asked = command_inputs::inputs(&text.line);
    if asked.is_empty() {
        return;
    }
    let muted = Palette::of(ui.ctx()).muted();
    ui.add_space(4.0);
    widgets::small_muted(ui, "Asks when it runs");
    for input in &asked {
        let current = input_types::type_of(&text.types, &input.var);
        let picked = ui
            .horizontal(|ui| {
                widgets::badge(ui, &input.label);
                picker(ui, input, &current, custom)
            })
            .inner;
        if current != InputType::builtin(TEXT) {
            ui.add(Label::new(small_ticks(&current.described(), muted)).wrap());
        }
        if let Some(kind) = picked {
            text.types.retain(|t| t.var != input.var);
            // Any text is what an input is without a type.
            if kind != InputType::builtin(TEXT) {
                let var = input.var.clone();
                text.types.push(TypedInput { var, kind });
            }
        }
    }
    widgets::small_muted(
        ui,
        "A value that doesn't fit its input's type stops the run, wherever it is run from.",
    );
}

/// The button that shows an input's type and the menu to choose another
/// from. Returns the type chosen this frame.
fn picker(
    ui: &mut Ui,
    input: &Input,
    current: &InputType,
    custom: &[CustomType],
) -> Option<InputType> {
    let pal = Palette::of(ui.ctx());
    let name = current.name();
    let room = Atom::custom(
        IdSalt::new(("type chevron", &input.var)),
        Vec2::new(CHEVRON + 2.0, CHEVRON),
    );
    let button = ui.add(Button::new((RichText::new(&name).small(), room)));
    let pad = ui.spacing().button_padding.x;
    let at = egui::pos2(
        button.rect.right() - pad - CHEVRON / 2.0,
        button.rect.center().y,
    );
    widgets::chevron(ui, at, true, pal.muted());
    let label = format!("Type of {}: {name}", input.label);
    button.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, &label));

    let mut picked = None;
    let chosen = match current {
        InputType::Builtin(id) => BUILTINS.iter().position(|b| b.id == id),
        InputType::Custom(own) => custom
            .iter()
            .position(|c| c == own)
            .map(|i| BUILTINS.len() + i),
        InputType::Newer(_) => None,
    };
    let start = chosen.unwrap_or(BUILTINS.len() + custom.len());
    let menu = menu::under(&button, &format!("Type of {}", input.label)).width(280.0);
    menu.start(start).show(|ui| {
        let mut item = |ui: &mut Ui, kind: InputType, shown: String| {
            let about = kind.described();
            let r = super::marks::choice(ui, kind == *current, shown).on_hover_ui(|ui| {
                ui.set_max_width(360.0);
                ui.add(Label::new(small_ticks(&about, pal.ink)).wrap());
            });
            if r.clicked() {
                picked = Some(kind);
            }
        };
        for b in BUILTINS {
            item(ui, InputType::builtin(b.id), b.name.to_string());
        }
        ui.separator();
        for c in custom {
            item(ui, InputType::Custom(c.clone()), c.name.clone());
        }
        // What the command has that the menu above doesn't: a type made on
        // another computer, one since changed or removed in Settings, or
        // one from a newer version.
        if chosen.is_none() {
            item(ui, current.clone(), format!("{name} (this command's copy)"));
        }
        menu::note(
            ui,
            "Point at a type to see what fits it. Make your own types in Settings.",
        );
    });
    picked.filter(|p| p != current)
}
