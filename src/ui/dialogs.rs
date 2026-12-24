//! Modal sheets and the one confirmation dialog every risky action uses.

use super::preview_view::ticks;
use super::theme::decor::{self, Part};
use super::theme::{self, Palette};
use super::{rows, scroll, sheets, widgets};
use egui::{Frame, Id, Label, Margin, Modal, Response, RichText, ScrollArea, Ui, UiBuilder};
use std::hash::Hash;

/// Start the safety delay for unsolicited requests only while visible.
pub(super) fn in_front(ui: &Ui) -> bool {
    let (now, left) = ui.input(|i| {
        let v = i.viewport();
        let now = i.focused && v.minimized != Some(true) && v.occluded != Some(true);
        // Nothing is drawn while the window is minimized, so the pass after
        // it returns is the first to hear that it ever left.
        let lost = |e: &egui::Event| matches!(e, egui::Event::WindowFocused(false));
        (now, i.events.iter().any(lost))
    });
    if now && left {
        // What waits for the window to be in front starts with the next pass.
        ui.ctx().request_repaint();
    }
    now && !left
}

pub const CONFIRM_WIDTH: f32 = 440.0;
/// A sheet's margin on every side.
const MARGIN: i8 = 24;
/// The space above a sheet's buttons.
const ROW_GAP: f32 = 12.0;
/// What a sheet leaves free under it.
const GAP_UNDER: f32 = 16.0;
/// What a sheet leaves free on either side, in a narrow window.
const GAP_BESIDE: f32 = 8.0;
/// The least a sheet's body keeps, in a window too short for more.
const LEAST_BODY: f32 = 48.0;

/// How wide a sheet is whose text gains by every bit of the window.
pub fn wide(ui: &Ui) -> f32 {
    (ui.ctx().content_rect().width() - 96.0).max(400.0)
}

pub fn sheet_frame(ui: &Ui) -> Frame {
    let pal = Palette::of(ui.ctx());
    let form = theme::form(ui.ctx());
    let edge = theme::visuals::edge(&form, ui.ctx().pixels_per_point());
    Frame::new()
        .fill(pal.surface)
        .stroke(egui::Stroke::new(edge, pal.sheet_edge))
        .corner_radius(form.sheet_radius)
        .inner_margin(Margin::same(MARGIN))
        .shadow(ui.visuals().window_shadow)
}

/// What a sheet's content asked for this frame.
pub struct SheetResponse<T> {
    pub inner: T,
    /// Escape or a click on the backdrop.
    pub dismissed: bool,
}

/// A modal sheet `width` wide, or as wide as the window allows.
/// `dismissable` lets Escape and the backdrop close it; a sheet in the
/// middle of work turns that off.
pub fn sheet<T>(
    ui: &Ui,
    id: impl Hash + std::fmt::Debug,
    width: f32,
    dismissable: bool,
    content: impl FnOnce(&mut Ui) -> T,
) -> SheetResponse<T> {
    let backdrop = Palette::of(ui.ctx()).dim;
    let id = Id::unique(id);
    // Zoomed in, or in a narrow window, its content wraps rather than
    // running off the window's sides.
    let room = ui.ctx().content_rect().width() - 2.0 * (f32::from(MARGIN) + GAP_BESIDE);
    let width = width.min(room).max(0.0);
    // Pinned near the top rather than centred, so a sheet whose content
    // grows or shrinks never moves under the pointer.
    let lends = super::tour::lends_room(ui.ctx());
    let window = ui.ctx().content_rect().height();
    let top = match lends {
        // Its title is at the edge of the window. In a very low one, what
        // the tour points at is there, and what the sheet has over it is
        // past the edge.
        true if window < 340.0 => 8.0 - super::tour::head(ui.ctx()),
        true => 8.0 - f32::from(MARGIN),
        false => (window * 0.08).clamp(24.0, 72.0),
    };
    // An area's content may only use the size it had last frame, so the
    // first frame offers the whole height; the sheet then shrinks to fit.
    let floor = super::tour::floor(ui.ctx()) - ui.ctx().content_rect().top();
    let tall = (floor - top - GAP_UNDER).max(LEAST_BODY);
    let area = Modal::default_area(id)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, top))
        .constrain(!lends)
        .default_size(egui::vec2(width + 48.0, tall));
    let layer = area.layer();
    sheets::enter(ui.ctx(), id, layer);
    let r = Modal::new(id)
        .area(area)
        .frame(sheet_frame(ui))
        .backdrop_color(backdrop)
        .show(ui.ctx(), |ui| {
            sheets::node(ui);
            ui.set_width(width);
            decor::part(ui, Part::Sheet, Margin::same(MARGIN), content)
        });
    sheets::leave(ui.ctx(), id, layer);
    super::tour::sheet_at(ui, r.response.rect.top());
    // The bar is a safe place to bring the window forward, and goes on
    // moving it and working its buttons. The backdrop stays over it, so a
    // click reaches none of the other controls there.
    let on_bar = super::window::under_sheet(ui.ctx(), &r.backdrop_response);
    let dismissed = dismissable && !on_bar && r.should_close();
    SheetResponse {
        inner: r.inner,
        dismissed,
    }
}

/// A title line for a sheet, with space under it. Screen readers hear the
/// sheet as a dialog of that name.
pub fn sheet_title(ui: &mut Ui, title: &str) {
    let r = widgets::heading(ui, title);
    titled(ui, &r);
}

/// Makes the heading `r` its sheet's title, with space under it.
pub(super) fn titled(ui: &mut Ui, r: &Response) {
    sheets::named_by(ui.ctx(), r.id);
    decor::title(ui, r.rect);
    ui.add_space(8.0 + theme::form(ui.ctx()).title_room);
}

/// `sheet_title` for a sheet nobody at this computer asked for, such as
/// another computer's request to pair. The keyboard goes to the first stop
/// of a sheet that opens, and here that is the title, which does nothing:
/// a key meant for what was being typed must not press a button.
pub fn sheet_title_unasked(ui: &mut Ui, title: &str) {
    super::unasked::sheet(ui.ctx(), ui.layer_id());
    let text = RichText::new(title).heading();
    let label = egui::Label::new(text).sense(egui::Sense::focusable_noninteractive());
    let r = ui.add(label);
    super::said::heading(ui, &r, title, 1);
    titled(ui, &r);
}

/// A sheet's content between its title and its buttons. It scrolls once
/// the window is too short for all of it, so the buttons stay on the window.
pub fn sheet_body<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    // Counted by itself, as the buttons are (`foot`): a line that comes to
    // show above it takes the keyboard off none of its fields.
    let id = ui.scope_id().with("a sheet's body");
    ui.scope_builder(UiBuilder::new().scope_id(id), |ui| {
        let area = scroll::in_margin(body_area(ui).0);
        paged(ui, area, add)
    })
    .inner
}

/// A sheet's body in `area`, which the page keys also scroll from what is
/// round it.
fn paged<R>(ui: &mut Ui, area: scroll::Area, add: impl FnOnce(&mut Ui) -> R) -> R {
    let add = |ui: &mut Ui| {
        let r = add(ui);
        super::scroll_pages::from_outside(ui);
        r
    };
    scroll::show(ui, area, add).inner
}

/// `sheet_body` for one of a sheet's tabs. `from_top` starts it at its top,
/// as a tab that is new since the sheet opened: the area remembers where it
/// was scrolled to before that.
pub fn sheet_tab<R>(ui: &mut Ui, from_top: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let area = body_area(ui).0;
    let area = match from_top {
        true => area.vertical_scroll_offset(0.0),
        false => area,
    };
    paged(ui, scroll::in_margin(area), add)
}

/// `sheet_body` for text to read, called `name`, such as Help's: while it
/// is taller than its room it is a stop, which the keys scroll.
pub fn sheet_text<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let area = scroll::in_margin(body_area(ui).0);
    scroll::text(ui, "sheet text", name, area, add).inner
}

/// The area a sheet's body scrolls in, and how tall it may get. Its bar
/// goes in the sheet's margin (`scroll::in_margin`).
pub(super) fn body_area(ui: &Ui) -> (ScrollArea, f32) {
    let spacing = ui.spacing();
    let row = right_row_height(ui);
    let under = match super::tour::lends_room(ui.ctx()) {
        // Its buttons are under the tour's player.
        true => 8.0,
        false => 2.0 * spacing.item_spacing.y + ROW_GAP + row + f32::from(MARGIN) + GAP_UNDER,
    };
    // A window too short even for that still shows a little of it, and
    // the rest by scrolling.
    let floor = super::tour::floor(ui.ctx());
    let room = (floor - ui.cursor().top() - under).max(LEAST_BODY);
    let area = ScrollArea::vertical()
        .id_salt(match super::tour::of_a_sheet(ui.ctx()) {
            true => "sheet on tour",
            false => "sheet body",
        })
        .max_height(room)
        // A sheet's content only has the height the sheet had last frame;
        // this lets a sheet whose content grew reach its room at once.
        .min_scrolled_height(room)
        .auto_shrink([false, true]);
    // It remembers where it was scrolled to when the sheet last closed.
    let area = match sheets::opens(ui.ctx()) {
        true => area.vertical_scroll_offset(0.0),
        false => area,
    };
    (area, room)
}

fn right_row_height(ui: &Ui) -> f32 {
    ui.spacing().interact_size.y + 4.0
}

/// Where a sheet's buttons go. egui makes a control's id by counting what
/// is drawn before it, so a body that comes to hold more would take the
/// keyboard off Close: these are counted by themselves.
fn foot<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.scope_id().with("a sheet's buttons");
    ui.scope_builder(UiBuilder::new().scope_id(id), add).inner
}

/// A one-line row of buttons on the right edge, made left to right. Its
/// height is fixed, so a sheet that remembers a larger size never pushes
/// the buttons down.
pub fn right_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let tall = right_row_height(ui);
    foot(ui, |ui| rows::at_right(ui, "buttons", tall, add))
}

/// Cancel on the left of the confirm button, both on the right edge.
/// Cancel is made first, so it is where the keyboard starts in a sheet
/// that asks before something risky. Returns Some(true) for confirm,
/// Some(false) for cancel.
pub fn button_row(
    ui: &mut Ui,
    confirm_label: &str,
    destructive: bool,
    enabled: bool,
) -> Option<bool> {
    answer(button_pair(ui, confirm_label, destructive, enabled))
}

/// `button_row` for what more is to be said of the two buttons.
pub(super) fn button_pair(
    ui: &mut Ui,
    confirm_label: &str,
    destructive: bool,
    enabled: bool,
) -> [Response; 2] {
    let fill = fill_of(ui, destructive);
    let room = ui.available_width();
    ui.add_space(ROW_GAP);
    right_row(ui, |ui| buttons(ui, room, enabled, confirm_label, fill)).inner
}

/// `button_pair` with `left` at the other end of their row, such as the
/// way to a tour of the sheet.
pub(super) fn button_pair_beside(
    ui: &mut Ui,
    confirm_label: &str,
    destructive: bool,
    enabled: bool,
    left: impl FnOnce(&mut Ui),
) -> [Response; 2] {
    let fill = fill_of(ui, destructive);
    let room = ui.available_width();
    ui.add_space(ROW_GAP);
    status_row(ui, left, |ui| {
        buttons(ui, room, enabled, confirm_label, fill)
    })
}

fn fill_of(ui: &Ui, destructive: bool) -> theme::Paint {
    let pal = Palette::of(ui.ctx());
    if destructive { pal.danger } else { pal.primary }
}

/// Keep a short status beside Save, in sight even when its form scrolls.
pub(super) fn save_row(
    ui: &mut Ui,
    save: &str,
    enabled: bool,
    status: impl FnOnce(&mut Ui),
) -> Option<bool> {
    answer(button_pair_beside(ui, save, false, enabled, status))
}

/// `right_row` with a short status on its left. There it is in sight
/// wherever the body is scrolled to, and moves nothing as it comes and goes.
pub(super) fn status_row<R>(
    ui: &mut Ui,
    status: impl FnOnce(&mut Ui),
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let row = rows::Ends::new(ui, "buttons").height(right_row_height(ui));
    foot(ui, |ui| row.truncate().show(ui, status, add).1)
}

/// Cancel and the confirm button, in a row with `room` for them. A label
/// that names a computer can be longer than that in a narrow window.
fn buttons(
    ui: &mut Ui,
    room: f32,
    enabled: bool,
    label: &str,
    fill: theme::Paint,
) -> [Response; 2] {
    let cancel = ui.button("Cancel");
    let left = room - cancel.rect.width() - ui.spacing().item_spacing.x;
    [cancel, widgets::filled_in(ui, left, enabled, label, fill)]
}

pub(super) fn answer([cancel, confirm]: [Response; 2]) -> Option<bool> {
    let clicked = cancel.clicked().then_some(false);
    clicked.or(confirm.clicked().then_some(true))
}

/// Asks before a risky action. Some(true) once confirmed, Some(false) on
/// Cancel, Escape or a click outside, None while it is still open.
pub fn confirm(
    ui: &mut Ui,
    id: impl Hash + std::fmt::Debug,
    title: &str,
    body: &str,
    confirm_label: &str,
    destructive: bool,
) -> Option<bool> {
    confirm_with(ui, id, title, body, confirm_label, destructive, |_| {})
}

/// `confirm` with extra content under the body, such as a command's text.
pub fn confirm_with(
    ui: &mut Ui,
    id: impl Hash + std::fmt::Debug,
    title: &str,
    body: &str,
    confirm_label: &str,
    destructive: bool,
    extra: impl FnOnce(&mut Ui),
) -> Option<bool> {
    let r = sheet(ui, id, CONFIRM_WIDTH, true, |ui| {
        sheet_title(ui, title);
        let ink = Palette::of(ui.ctx()).ink;
        ui.add(Label::new(ticks(body, ink)).wrap());
        extra(ui);
        button_row(ui, confirm_label, destructive, true)
    });
    if r.dismissed {
        return Some(false);
    }
    r.inner
}
