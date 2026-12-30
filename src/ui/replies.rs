//! Answers go straight to the local process. They never enter the activity
//! log, the network protocol, a command's saved inputs or another step.
use super::theme::Palette;
use super::{links, output_keyboard, said, tick_mark, widgets};
use crate::commands::Replies;
use egui::{Id, RichText, TextEdit, Ui};

/// The room for what stands behind the field, and the least for the field.
const REST: f32 = 290.0;
const LEAST: f32 = 112.0;

#[derive(Default)]
pub(super) struct Draft {
    text: String,
    show: bool,
    closed: bool,
    error: Option<&'static str>,
}

impl Draft {
    /// Draws the field, or that its input has ended, after words that go by
    /// `id`, and returns which those are. All of it on one line where that
    /// has room: few commands ask for anything, and the line's room stays
    /// under the output of each once the run is over.
    pub(super) fn field(&mut self, ui: &mut Ui, input: &Replies, label: &str, id: Id) -> Id {
        let muted = Palette::of(ui.ctx()).muted();
        let words = |says: &str| RichText::new(says).small().color(muted);
        if self.closed {
            let line = |ui: &mut Ui| output_keyboard::words(ui, id, words("Input ended")).id;
            return ui.horizontal(line).inner;
        }
        ui.push_id(input.id, |ui| {
            let line = ui.horizontal_wrapped(|ui| {
                let says = output_keyboard::words(ui, id, words("Reply to a prompt")).id;
                let width = (ui.available_size_before_wrap().x - REST).max(LEAST);
                let edit = TextEdit::singleline(&mut self.text)
                    .password(!self.show)
                    .hint_text("Press Enter to send")
                    .desired_width(width);
                let field = widgets::field(ui, edit);
                ui.ctx().accesskit_node_builder(field.id, |n| {
                    n.set_label(format!("Command input for {label}"))
                });
                // egui's undo buffer would otherwise keep a submitted password.
                if let Some(mut state) = TextEdit::load_state(ui.ctx(), field.id) {
                    state.clear_undoer();
                    TextEdit::store_state(ui.ctx(), field.id, state);
                }
                let enter = widgets::entered(ui, &field);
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
                says
            });
            if let Some(error) = self.error {
                widgets::error_text(ui, error);
            }
            line.inner
        })
        .inner
    }
}
