//! Answers go straight to the local process. They never enter the activity
//! log, the network protocol, a command's saved inputs or another step.
use super::{links, said, tick_mark, widgets};
use crate::commands::Replies;
use egui::{Key, TextEdit, Ui};

#[derive(Default)]
pub(super) struct Draft {
    text: String,
    show: bool,
    closed: bool,
    error: Option<&'static str>,
}

impl Draft {
    pub(super) fn field(&mut self, ui: &mut Ui, input: &Replies, label: &str) {
        if self.closed {
            widgets::small_muted(ui, "Input ended");
            return;
        }
        ui.push_id(input.id, |ui| {
            widgets::small_muted(ui, "Reply to a prompt here. Press Enter to send one line.");
            ui.horizontal_wrapped(|ui| {
                let width = (ui.available_width() - 290.0).max(112.0);
                let edit = TextEdit::singleline(&mut self.text)
                    .password(!self.show)
                    .hint_text("Command input")
                    .desired_width(width);
                let field = ui.add(edit);
                ui.ctx().accesskit_node_builder(field.id, |n| {
                    n.set_label(format!("Command input for {label}"))
                });
                // egui's undo buffer would otherwise keep a submitted password.
                if let Some(mut state) = TextEdit::load_state(ui.ctx(), field.id) {
                    state.clear_undoer();
                    TextEdit::store_state(ui.ctx(), field.id, state);
                }
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                let send =
                    said::named(ui.button("Send"), &format!("Send input to {label}")).clicked();
                let show = tick_mark::checkbox(ui, &mut self.show, "Show input");
                ui.ctx().accesskit_node_builder(show.id, |n| {
                    n.set_label(format!("Show input for {label}"))
                });
                links::room(ui);
                let end = said::named(
                    widgets::quiet(ui, "End input", None),
                    &format!("End input for {label}"),
                )
                .clicked();
                if send || enter || end {
                    self.error = input.send((!end).then(|| self.text.clone())).err();
                    if self.error.is_none() {
                        self.closed = end;
                        self.text.clear();
                        self.show = false;
                    }
                    if !end {
                        field.request_focus();
                    }
                }
            });
            if let Some(error) = self.error {
                widgets::error_text(ui, error);
            }
        });
    }
}
