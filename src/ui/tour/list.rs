//! The tours as Help lists them.

use super::{Topic, claims};
use crate::ui::{held, rows, said, tips::Tips as _, widgets};
use egui::Ui;

const FILM: &str = "Project Transfer highlights";

/// What was asked for in the list.
pub(in crate::ui) enum Listed {
    /// The highlights.
    Film,
    Tour(Topic),
}

/// The highlights and every tour with a button that starts it, and which was
/// pressed. Some tours are of the project that shows, so they need
/// `a_project` in the list; `any` is whether another group has one.
pub(in crate::ui) fn list(ui: &mut Ui, a_project: bool, any: bool) -> Option<Listed> {
    let mut pressed = None;
    let row = rows::Ends::new(ui, "the highlights").wrap();
    let about = |ui: &mut Ui| {
        ui.vertical(|ui| {
            widgets::section(ui, FILM);
            widgets::muted(ui, claims::FILM.text);
        });
    };
    let watch = |ui: &mut Ui| said::named(ui.button("Watch"), &format!("Watch {FILM}")).clicked();
    if row.show(ui, about, watch).1 {
        pressed = Some(Listed::Film);
    }
    widgets::next_section(ui, "Tours");
    ui.label(claims::LIST.text);
    ui.add_space(10.0);
    for &topic in Topic::ALL {
        let row = rows::Ends::new(ui, ("a tour", topic.name())).wrap();
        let about = |ui: &mut Ui| {
            ui.vertical(|ui| {
                widgets::section(ui, topic.name());
                widgets::muted(ui, topic.about().text);
            });
        };
        let start = |ui: &mut Ui| {
            if topic == Topic::Preview {
                widgets::small_muted(ui, claims::IN_A_PREVIEW.text);
                return false;
            }
            let on = a_project || !topic.of_a_project();
            let r = held::button(ui, on, egui::Button::new("Start"));
            let r = said::named(r, &format!("Start the tour {}", topic.name()));
            r.off(match any {
                true => "Show a group with a project first.",
                false => "Add a project first.",
            })
            .clicked()
        };
        if row.show(ui, about, start).1 {
            pressed = Some(Listed::Tour(topic));
        }
        ui.add_space(8.0);
    }
    pressed
}
