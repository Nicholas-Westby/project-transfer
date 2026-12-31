//! The choice of a built-in command in the sheet that adds one: a row for
//! what paired computers may do, one for what goes on as files change and
//! one for this computer itself.

use super::add_command::Draft;
use super::{arrows, continuous_sheet, marks, widgets};
use crate::backup::Operation;
use crate::core::{GrantKind, UiState};
use crate::model::{Direction, Project};
use crate::remote_commands::continuous_label;
use egui::{Align, Layout, RichText, Ui, vec2};

const FOR_OTHERS: &str = "For paired computers";
const CONTINUOUS: &str = "As files change";
const HERE: &str = "On this computer";

/// The least that a row's choices get beside its caption. With less they
/// would stand one under the other, so the caption goes over them.
const BESIDE: f32 = 300.0;

pub(super) fn choose(ui: &mut Ui, s: &UiState, p: &Project, d: &mut Draft) {
    let wide = [FOR_OTHERS, CONTINUOUS, HERE]
        .map(|title| widgets::text_width(ui, RichText::new(title).small()))
        .into_iter()
        .fold(0.0, f32::max);
    let beside = (ui.available_width() - wide >= BESIDE).then_some(wide);
    // One group to the arrow keys, as one of them all is chosen.
    arrows::group(ui, |ui| {
        part(ui, FOR_OTHERS, beside, |ui| {
            for kind in [
                GrantKind::Pull,
                GrantKind::Push,
                GrantKind::Status,
                GrantKind::Compare,
            ] {
                granted(ui, d, kind);
            }
        });
        part(ui, CONTINUOUS, beside, |ui| {
            for way in [Direction::Push, Direction::Pull] {
                let on = d.continuous.as_ref().is_some_and(|c| c.direction() == way);
                if marks::choice(ui, on, continuous_label(way)).clicked() && !on {
                    d.continuous = Some(continuous_sheet::Draft::new(s, p, way));
                    d.configuration = None;
                }
            }
        });
        part(ui, HERE, beside, |ui| {
            granted(ui, d, GrantKind::Environment);
            for op in [Operation::Backup, Operation::Restore] {
                if marks::choice(ui, d.configuration == Some(op), op.label()).clicked() {
                    (d.configuration, d.continuous) = (Some(op), None);
                }
            }
        });
    });
}

/// A row of choices, with its caption `beside` them, that wide, or over them.
fn part(ui: &mut Ui, title: &str, beside: Option<f32>, choices: impl FnOnce(&mut Ui)) {
    let Some(wide) = beside else {
        widgets::small_muted(ui, title);
        ui.horizontal_wrapped(choices);
        return;
    };
    ui.horizontal(|ui| {
        let size = vec2(wide, ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(wide);
            widgets::small_muted(ui, title);
        });
        ui.horizontal_wrapped(choices);
    });
}

/// One that paired computers are ticked for.
fn granted(ui: &mut Ui, d: &mut Draft, kind: GrantKind) {
    let on = d.configuration.is_none() && d.continuous.is_none() && d.grant == kind;
    if marks::choice(ui, on, kind.command().1).clicked() {
        d.grant = kind;
        (d.configuration, d.continuous) = (None, None);
    }
}
