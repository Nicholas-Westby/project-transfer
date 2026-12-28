//! Where the keyboard is, shown on controls that have no frame of their
//! own: links, icon buttons, the More button and list headers. Framed
//! buttons draw the same ring themselves.

use egui::{
    CollapsingHeader, CollapsingResponse, Context, CornerRadius, EventFilter, Id, IdMap, Key, Rect,
    Response, Stroke, Ui, UiBuilder,
};
use std::fmt::Debug;
use std::hash::Hash;

/// Draws `add` with ids that go by `name`, which is its own among all that
/// `ui` draws. egui counts what was drawn before into the ids it makes,
/// `push_id`'s too, so a line that came or went above a control would take
/// the keyboard off it.
pub fn keep<R>(ui: &mut Ui, name: impl Hash + Debug, add: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.scope_id().with(name);
    keep_as(ui, id, add)
}

/// `keep` by an `id` of the caller's, for what can stand in more than one
/// place of a part of the window.
pub fn keep_as<R>(ui: &mut Ui, id: Id, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(UiBuilder::new().scope_id(id), add).inner
}

/// Whether something that `ui` has drawn in this frame has the keyboard. By
/// where it was in the last one, it could be in what moved there since.
pub fn inside(ui: &Ui) -> bool {
    let Some(id) = ui.memory(|m| m.focused()) else {
        return false;
    };
    let drawn = ui.ctx().viewport(|v| v.this_pass.widgets.get(id).copied());
    drawn.is_some_and(|w| w.layer_id == ui.layer_id() && ui.min_rect().contains(w.rect.center()))
}

/// `keep`, for controls that go or turn off with what they did. Returns also
/// whether the keyboard was on one of them, or came back to it from a sheet
/// it opened, and so is nowhere now: then something near it takes it.
pub fn watch<R>(ui: &mut Ui, name: impl Hash + Debug, add: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
    keep(ui, name, |ui| {
        let r = add(ui);
        let key = ui.scope_id().with("had the keyboard");
        let pass = ui.ctx().cumulative_pass_nr();
        let kept = ui.data(|d| d.get_temp::<(u64, Option<Id>)>(key));
        // Out of sight for a while, it lost nothing by it.
        let had = kept.and_then(|(at, id)| id.filter(|_| at + 1 >= pass));
        let works = |id| {
            let drawn = ui.ctx().viewport(|v| v.this_pass.widgets.get(id).copied());
            drawn.is_some_and(|w| w.enabled)
        };
        let (has, top) = ui.memory(|m| (m.focused(), m.top_modal_layer()));
        let covered = top.is_some_and(|l| l != ui.layer_id());
        let gone = had.is_some_and(|id| !works(id) && has.is_none_or(|now| now == id));
        let lost = gone && !covered;
        let has = match has {
            _ if lost => None,
            Some(id) if works(id) && inside(ui) => Some(id),
            // From one sheet to the next, nothing has it for a moment.
            _ if covered => had,
            _ => None,
        };
        ui.data_mut(|d| d.insert_temp(key, (pass, has)));
        (r, lost)
    })
}

/// `keep`, for a control that makes room while what it started runs: `add`
/// is None then. The keyboard that went with it comes back with it, unless
/// something else has it by now.
pub fn comes_back(
    ui: &mut Ui,
    name: impl Hash + Debug,
    add: Option<impl FnOnce(&mut Ui) -> Response>,
) -> Option<Response> {
    let id = ui.scope_id().with(name);
    let key = id.with("had the keyboard");
    let had = ui.data(|d| d.get_temp::<Option<Id>>(key)).flatten();
    let r = add.map(|add| keep_as(ui, id, add));
    let has = ui.memory(|m| m.focused());
    let has = match &r {
        Some(r) if has == Some(r.id) => has,
        // Not where its user let go of it: it is new in this frame.
        Some(r) => had.filter(|id| {
            let stood = ui.ctx().viewport(|v| v.prev_pass.widgets.contains(*id));
            let back = *id == r.id && has.is_none() && !stood;
            if back {
                r.request_focus();
            }
            back
        }),
        None => had.filter(|id| has.is_none_or(|now| now == *id)),
    };
    ui.data_mut(|d| d.insert_temp(key, has));
    r
}

/// Where a control draws its box while it is lit: under the pointer,
/// pressed or with the keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lit {
    pub at: Rect,
    /// What would cut it off.
    pub clip: Rect,
    pub ring: Ring,
}

/// Who draws the ring round a control that has the keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ring {
    /// The control, or in its place a heavy look (`decor::finish`).
    Usual,
    /// The control in every look, as round one line of a long list, where
    /// there is no room for a heavy one.
    Own,
    /// A heavy look alone. In others only a part of the control lights up,
    /// such as the small box of a checkbox.
    Heavy,
}

/// The boxes of this pass that reach past the controls they are for.
#[derive(Clone, Default)]
struct Boxes {
    pass: u64,
    of: IdMap<Lit>,
}

fn boxes_id() -> Id {
    Id::unique("lit boxes")
}

/// Notes that the control `id` draws its box at `at` while it is lit. Every
/// control whose box is not its own rect says so, lit or not: the test over
/// every screen (tests/ui/lit_boxes.rs) holds the boxes clear of what is
/// round them, and a heavy look rings them. So does every one without a
/// frame, or that look would ring it well outside, as it does a button.
pub fn note(ui: &Ui, id: Id, at: Rect) {
    note_as(ui, id, at, Ring::Usual);
}

/// `note` for a control whose ring is not drawn as others' are.
pub fn note_as(ui: &Ui, id: Id, at: Rect, ring: Ring) {
    let (pass, clip) = (ui.ctx().cumulative_pass_nr(), ui.clip_rect());
    let lit = Lit { at, clip, ring };
    ui.data_mut(|d| {
        let boxes = d.get_temp_mut_or_default::<Boxes>(boxes_id());
        if boxes.pass != pass {
            boxes.of.clear();
            boxes.pass = pass;
        }
        boxes.of.insert(id, lit);
    });
}

/// The box of the control `id`, if the last pass noted one.
pub fn lit(ctx: &Context, id: Id) -> Option<Lit> {
    ctx.data(|d| d.get_temp::<Boxes>(boxes_id()))?
        .of
        .get(&id)
        .copied()
}

/// The ring a focused control gets: the stroke framed buttons draw.
pub fn stroke(ui: &Ui) -> Stroke {
    ui.visuals().widgets.active.bg_stroke
}

/// Draws the ring round `rect` while `r` has the keyboard, unless the look
/// draws one round every control that does.
pub fn ring(ui: &Ui, r: &Response, rect: Rect) {
    if r.has_focus() && !super::theme::form(ui.ctx()).heavy {
        around(ui, rect);
    }
}

/// Draws the ring round `rect`.
pub fn around(ui: &Ui, rect: Rect) {
    let radius = CornerRadius::same(super::theme::form(ui.ctx()).radius);
    ui.painter()
        .rect_stroke(rect, radius, stroke(ui), egui::StrokeKind::Inside);
}

/// Leaves the keys that `keep` names to `r` while it has the keyboard.
/// Else an arrow takes the keyboard to the control next in its direction,
/// which can be the button that starts a transfer.
pub fn hold(ui: &Ui, r: &Response, keep: EventFilter) {
    if !r.has_focus() {
        return;
    }
    ui.memory_mut(|m| m.set_focus_lock_filter(r.id, keep));
    if r.gained_focus() {
        // egui holds them from the frame after the keyboard came: have that
        // frame now, before the next key.
        ui.ctx().request_repaint();
    }
}

/// Keeps the arrows from taking the keyboard to `r`. Tab still does, and
/// so does a screen reader.
pub fn not_by_arrow(ui: &Ui, r: &Response) {
    let arrows = [
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
    ];
    if !r.has_focus() && ui.input(|i| arrows.iter().any(|a| i.key_pressed(*a))) {
        // Only in this frame, as a screen reader could not reach it either.
        ui.memory_mut(|m| m.ignore_focus(r.id));
    }
}

/// Right opens the list under `header` and Left shuts it, as in a file
/// manager. Neither goes on to what stands beside it.
fn by_arrow(ui: &Ui, header: &Response) -> Option<bool> {
    let sideways = EventFilter {
        horizontal_arrows: true,
        ..Default::default()
    };
    hold(ui, header, sideways);
    if !header.has_focus() || header.gained_focus() {
        return None;
    }
    let pressed = |key| ui.input(|i| i.modifiers.is_none() && i.key_pressed(key));
    let opens = pressed(Key::ArrowRight);
    (opens || pressed(Key::ArrowLeft)).then_some(opens)
}

/// Shows a list under a header that opens and shuts it. egui draws such a
/// header the same with the keyboard on it as without.
pub fn collapsing<R>(
    ui: &mut Ui,
    header: CollapsingHeader,
    body: impl FnOnce(&mut Ui) -> R,
) -> CollapsingResponse<R> {
    let r = header.show(ui, body);
    let button = &r.header_response;
    // The header makes its id inside its own Ui. Use that actual id for
    // both the request and the state, then let egui draw the change.
    let asked = super::said::expansion(ui.ctx(), button.id).or_else(|| by_arrow(ui, button));
    if button.enabled()
        && let Some(open) = asked
        && let Some(mut state) = egui::collapsing_header::CollapsingState::load(ui.ctx(), button.id)
        && state.is_open() != open
    {
        state.toggle(ui);
        state.store(ui.ctx());
    }
    note(ui, button.id, button.rect);
    ring(ui, button, button.rect);
    r
}
