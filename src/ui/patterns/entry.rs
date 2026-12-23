use super::{Editor, rows, toggle, widgets};
use egui::{Response, TextEdit, Ui};

impl Editor {
    pub(super) fn input(&mut self, ui: &mut Ui, ready: bool) -> (Response, bool) {
        let add = |ui: &mut Ui| {
            ui.add_enabled(ready, egui::Button::new("Add pattern"))
                .clicked()
        };
        let Some(name) = self.alongside.as_mut() else {
            let (r, (clicked, focus)) = rows::Ends::new(ui, "add pattern").least(130.).show(
                ui,
                |ui| field(ui, &mut self.pattern, "New pattern", "*.log"),
                |ui| (add(ui), toggle(ui, &mut self.alongside)),
            );
            self.focus_condition = focus;
            let submit = clicked || widgets::entered(ui, &r);
            return (r, submit);
        };
        let mut pattern = |ui: &mut Ui| {
            widgets::muted(ui, "Pattern");
            field(ui, &mut self.pattern, "New pattern", "*.log")
        };
        let mut condition = |ui: &mut Ui| {
            widgets::muted(ui, "Only alongside");
            field(ui, name, "Only alongside, file name pattern", "*.csproj")
        };
        let (r, c) = if ui.available_width() > 340. {
            ui.columns(2, |cols| (pattern(&mut cols[0]), condition(&mut cols[1])))
        } else {
            (ui.vertical(pattern).inner, ui.vertical(condition).inner)
        };
        if std::mem::take(&mut self.focus_condition) {
            c.request_focus();
        }
        widgets::small_muted(
            ui,
            "A matching file in the same folder on either computer activates this rule.",
        );
        let clicked = ui
            .horizontal_wrapped(|ui| {
                let add = add(ui);
                toggle(ui, &mut self.alongside);
                add
            })
            .inner;
        if self.alongside.is_none() {
            // Its field is gone and its button is made elsewhere from now
            // on: the keyboard goes to the field that stays.
            r.request_focus();
        }
        let submit = clicked || widgets::entered(ui, &c) || widgets::entered(ui, &r);
        (r, submit)
    }
}

pub(super) fn field(ui: &mut Ui, draft: &mut String, label: &str, hint: &str) -> Response {
    let r = widgets::field(
        ui,
        TextEdit::singleline(draft)
            .id(ui.make_persistent_id(label))
            .hint_text(widgets::hint(hint).monospace())
            .font(egui::TextStyle::Monospace)
            .desired_width(f32::INFINITY),
    );
    crate::ui::command_fields::named(&r, label, draft);
    r
}
