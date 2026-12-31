//! What a screen reader is told beyond what egui says by itself: a button
//! named after the thing it acts on, headings and their level, a spinner
//! by the words beside it, texts that change by themselves, an error tied
//! to its field, markers and groups.

use super::theme::Palette;
use egui::accesskit::{Action, Invalid, Live};
use egui::{Context, Id, Label, Popup, Response, RichText, Role, Spinner, Ui, WidgetInfo};

/// `r`, a button whose words ("Delete") repeat on every row, named after
/// what it acts on ("Delete Fetch dependencies"). The name starts with the
/// words shown, so a person using voice control can say them.
pub fn named(r: Response, name: &str) -> Response {
    let enabled = r.enabled();
    r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
    r
}

/// `r`, a heading of `level` (1 for a sheet's title, 2 for a part of it),
/// so a screen reader can list the headings and jump between them.
pub fn heading(ui: &Ui, r: &Response, text: &str, level: usize) {
    r.widget_info(|| WidgetInfo::labeled(Role::Heading, true, text));
    ui.ctx()
        .accesskit_node_builder(r.id, |n| n.set_level(level));
}

/// Windows UI Automation asks for a particular state where egui only
/// handles a click. Asking twice for the same state must keep it there.
pub fn expansion(ctx: &Context, id: Id) -> Option<bool> {
    ctx.input(|i| {
        if i.has_accesskit_action_request(id, Action::Expand) {
            Some(true)
        } else if i.has_accesskit_action_request(id, Action::Collapse) {
            Some(false)
        } else {
            None
        }
    })
}

/// Keep the popup's usual click handling unless a reader asked it to open or shut.
pub fn popup<'a>(r: &Response, popup: Popup<'a>) -> Popup<'a> {
    if r.enabled()
        && let Some(open) = expansion(&r.ctx, r.id)
    {
        return popup.open_memory(Some(open.into()));
    }
    popup
}

/// Whether `r` shows what it opens, for a button that opens or shuts it.
pub fn expanded(r: &Response, open: bool) {
    r.ctx.accesskit_node_builder(r.id, |n| {
        n.set_expanded(open);
        if r.enabled() {
            n.add_action(if open {
                Action::Collapse
            } else {
                Action::Expand
            });
        }
    });
}

/// A spinner and beside it `words`, which say what it waits for, on as
/// many lines as they need: in a row a label stays on one unless told, and
/// a long name in it made a sheet too wide. The spinner's own name is
/// short, so a screen reader does not say those words twice.
pub fn busy(ui: &mut Ui, words: impl Into<String>) {
    let ink = Palette::of(ui.ctx()).muted();
    ui.horizontal(|ui| {
        let size = ui.spacing().interact_size.y;
        spinner(ui, size, "Working");
        ui.add(Label::new(RichText::new(words).color(ink)).wrap());
    });
}

/// A spinner of `size`, named by what it waits for.
pub fn spinner(ui: &mut Ui, size: f32, name: &str) -> Response {
    let r = ui.add(Spinner::new().size(size));
    r.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, name));
    r
}

/// `r`, a progress bar, named `name`; it keeps the value egui gives it.
pub fn progress(ui: &Ui, r: &Response, name: &str) {
    let name = name.to_owned();
    ui.ctx().accesskit_node_builder(r.id, |n| n.set_label(name));
}

/// `r` is a text that changes by itself: said when it changes, once the
/// reader is quiet.
pub fn polite(ui: &Ui, r: &Response) {
    ui.ctx()
        .accesskit_node_builder(r.id, |n| n.set_live(Live::Polite));
}

/// `r` is an error: said at once.
pub fn error(ui: &Ui, r: &Response) {
    ui.ctx()
        .accesskit_node_builder(r.id, |n| n.set_live(Live::Assertive));
}

/// The error `error` is about `field`: the field is marked as wrong and
/// described by the error, which is said at once.
pub fn error_of(ui: &Ui, field: &Response, error: &Response) {
    self::error(ui, error);
    let by = error.id.accesskit_id();
    ui.ctx().accesskit_node_builder(field.id, |n| {
        n.set_invalid(Invalid::True);
        n.push_described_by(by);
    });
}

/// `r`, a text field, named `name` for a screen reader where no label
/// beside it says what it is for.
pub fn field(ui: &Ui, r: &Response, name: &str) {
    let name = name.to_owned();
    ui.ctx().accesskit_node_builder(r.id, |n| n.set_label(name));
}

/// `r`, a control that something beside it says more of: that is read with
/// its name, as Tab goes past a text.
pub fn described(r: &Response, more: &str) {
    r.ctx
        .accesskit_node_builder(r.id, |n| n.set_description(more));
}

/// `r`, a field that must have an answer before its sheet goes on.
pub fn required(r: &Response) {
    r.ctx.accesskit_node_builder(r.id, |n| n.set_required());
}

/// `r`, a label that shows `text` with something drawn in it (a dot, an
/// arrow), named by `text` alone.
pub fn label(r: &Response, text: &str) {
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
}

/// `r`, a marker the app draws in what another computer wrote, such as
/// "‹3 empty lines›": named `name`, and said to be a marker, which no text
/// another computer writes can be.
pub fn marker(ui: &Ui, r: &Response, name: &str) {
    label(r, name);
    ui.ctx()
        .accesskit_node_builder(r.id, |n| n.set_role_description("marker"));
}

/// `ui`, a frame round words that belong together, such as another
/// computer's reason: a group named by `by`, the words that head it.
pub fn group(ui: &Ui, by: &Response) {
    let by = by.id.accesskit_id();
    ui.ctx().accesskit_node_builder(ui.unique_id(), |n| {
        n.set_role(Role::Group);
        n.push_labelled_by(by);
    });
}

/// `r`, a checkbox whose words repeat on every row, named `name`.
pub fn checkbox(r: &Response, checked: bool, name: &str) {
    let enabled = r.enabled();
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, checked, name));
}
