//! The tours as Help lists them.

use super::Topic;
use crate::ui::{held, rows, said, tips::Tips as _, widgets};
use egui::Ui;

/// Every tour with a button that starts it, and which was pressed. Some
/// are of the project that shows, so they need `a_project`.
pub(in crate::ui) fn list(ui: &mut Ui, a_project: bool) -> Option<Topic> {
    let mut pressed = None;
    ui.label(
        "A tour points at a few controls and says what each is for. Listen or read \
         along. You'll find the same tours under Tour in the window.",
    );
    ui.add_space(10.0);
    for topic in Topic::ALL {
        let row = rows::Ends::new(ui, ("a tour", topic.name())).wrap();
        let about = |ui: &mut Ui| {
            ui.vertical(|ui| {
                widgets::section(ui, topic.name());
                widgets::muted(ui, topic.about());
            });
        };
        let start = |ui: &mut Ui| {
            if topic == Topic::Preview {
                widgets::small_muted(ui, "Choose Tour in a preview.");
                return false;
            }
            let on = a_project || !topic.of_a_project();
            let r = held::button(ui, on, egui::Button::new("Start"));
            let r = said::named(r, &format!("Start the tour {}", topic.name()));
            r.off("Add a project first.").clicked()
        };
        if row.show(ui, about, start).1 {
            pressed = Some(topic);
        }
        ui.add_space(8.0);
    }
    pressed
}
