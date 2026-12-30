//! Menus that open under a button. egui's own menu style pads items 2
//! points across and none up and down, so a highlighted item's text sits
//! crowded in a box the row height makes tall, unlike every other button,
//! which gets the theme's button padding. These keep that padding, and
//! clippy.toml turns away egui's ready-made menus.
//!
//! They also see to the keyboard and to screen readers, where egui stops
//! at the arrow keys: a menu opened without the pointer puts the keyboard
//! on its first item (or where `start` says), choosing an item with a key
//! closes it as a click does, closing gives the keyboard back to the
//! button, and a menu closes when Tab leaves it. The button says that it
//! has a menu and whether it is open, and what is in it are menu items.
//! One that is taller than the window scrolls, so that its end is in reach.

use super::{scroll, widgets};
use egui::accesskit::{Action, HasPopup, Role};
use egui::containers::menu::menu_style;
use egui::{Context, Frame, Id, InnerResponse, Key, LayerId, Margin, Modifiers, Popup};
use egui::{Response, ScrollArea, Style, Ui, Vec2, vec2};

mod stays;

/// What a menu leaves free at the window's edge.
const EDGE: f32 = 8.0;

/// A menu under a button, made by `under`.
pub struct Menu<'a> {
    popup: Popup<'a>,
    button: Response,
    start: usize,
    /// It belongs to a row, which does something else when pressed.
    of_row: bool,
    /// It has a field in it and closes by what it shows alone.
    stays: bool,
}

/// A menu under `button`, which screen readers hear as `name`. Its items
/// are padded as buttons are everywhere else, with egui's menu look: items
/// without an outline but for the one the keyboard is on, and no fill
/// until pointed at or chosen.
#[allow(clippy::disallowed_methods)] // Where every menu is made.
pub fn under<'a>(button: &Response, name: &str) -> Menu<'a> {
    let popup = Popup::menu(button)
        .accessible_name(name)
        .style(|style: &mut Style| {
            let padding = style.spacing.button_padding;
            let ring = style.visuals.widgets.active.bg_stroke;
            menu_style(style);
            style.spacing.button_padding = padding;
            // egui's menus take the outline off every state, focus included,
            // which leaves a chosen item looking the same with the keyboard on it.
            style.visuals.widgets.active.bg_stroke = ring;
        });
    Menu {
        popup,
        button: button.clone(),
        start: 0,
        of_row: false,
        stays: false,
    }
}

/// The menu of the row `row`, for what else can be done with it: under the
/// pointer on a right-click, a long touch or, on a Mac, a click with Control;
/// and under the row for the menu key, Shift+F10 or a screen reader.
pub fn of_row<'a>(row: &Response, name: &str) -> Menu<'a> {
    let mut menu = under(row, name);
    let id = menu.popup.get_id();
    let by_pointer = row.secondary_clicked() || control_clicked(row);
    let by_key = row.enabled() && asked_by_key(row);
    let place = id.with("under the pointer");
    if by_pointer || by_key {
        row.ctx.data_mut(|d| d.insert_temp(place, by_pointer));
    }
    // A press of the row itself does what the row does and shuts its menu.
    let set = match by_pointer || by_key {
        true => Some(true),
        false if row.clicked() => Some(false),
        false => None,
    };
    menu.popup = menu.popup.open_memory(set.map(egui::SetOpenCommand::Bool));
    if row.ctx.data(|d| d.get_temp(place)).unwrap_or(false) {
        menu.popup = menu.popup.at_pointer_fixed();
    }
    menu.of_row = true;
    menu
}

/// Whether `row` was clicked with Control on a Mac, which asks for its menu
/// there. macOS reports it as a click of the main button.
pub fn control_clicked(row: &Response) -> bool {
    let mac = crate::model::Os::current() == crate::model::Os::MacOs;
    mac && row.clicked() && row.ctx.input(|i| i.modifiers.ctrl && !i.modifiers.command)
}

fn asked_by_key(row: &Response) -> bool {
    let has_it = row.has_focus();
    row.ctx.input_mut(|i| {
        i.has_accesskit_action_request(row.id, Action::ShowContextMenu)
            || has_it
                && (i.consume_key(Modifiers::NONE, Key::Menu)
                    || i.consume_key(Modifiers::SHIFT, Key::F10))
    })
}

/// The most room a menu under `button` can have and still show whole: egui
/// puts it over or under the button, from either of its ends, wherever it
/// fits.
pub fn room(ui: &Ui, button: &Response) -> Vec2 {
    let (window, at) = (ui.ctx().content_rect().shrink(EDGE), button.rect);
    let frame = ui.spacing().menu_margin.sum() + Vec2::splat(2.0);
    let wide = (window.right() - at.left()).max(at.right() - window.left());
    let tall = (window.bottom() - at.bottom()).max(at.top() - window.top());
    vec2(wide, tall) - frame
}

/// The most height a menu can have in the window, over its own button if it
/// must be.
fn tallest(ui: &Ui) -> f32 {
    let frame = ui.spacing().menu_margin.sum().y + 2.0;
    ui.ctx().content_rect().shrink(EDGE).height() - frame
}

/// A menu's items in a list that scrolls once it is taller than `tall`.
pub fn list<R>(ui: &mut Ui, tall: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let area = ScrollArea::vertical()
        .max_height(tall)
        // egui lays a menu out in 400 points of height at first.
        .min_scrolled_height(tall);
    let out = scroll::show(ui, area, add);
    // The pass that finds how wide a menu is draws no bar yet. One that
    // comes would take its room from the items and break their words.
    if ui.is_sizing_pass() && out.content_size.y > tall {
        let bar = ui.spacing().scroll.allocated_width();
        ui.set_min_width(ui.min_rect().width() + bar);
    }
    out.inner
}

/// What a menu keeps from frame to frame while it is open.
#[derive(Clone, Copy, Default)]
struct Kept {
    /// A key or a screen reader opened it, or the keyboard has been in it:
    /// closing it gives the keyboard back to the button.
    keyboard: bool,
    /// Its first item is still to take the keyboard.
    enter: bool,
    /// The keyboard has been in it or on its button, so it can leave. One
    /// a screen reader opens while the keyboard is in a field elsewhere
    /// must not close over that.
    reached: bool,
}

impl Menu<'_> {
    pub fn width(mut self, width: f32) -> Self {
        self.popup = self.popup.width(width);
        self
    }

    /// Has the keyboard start on the item at `start` instead of the first:
    /// on what is chosen, so that choosing at once changes nothing.
    pub fn start(mut self, start: usize) -> Self {
        self.start = start;
        self
    }

    /// Open whatever was clicked, for a test.
    #[cfg(test)]
    pub fn open(mut self, open: bool) -> Self {
        self.popup = self.popup.open(open);
        self
    }

    /// Shows the menu while it is open.
    pub fn show<R>(self, content: impl FnOnce(&mut Ui) -> R) -> Option<InnerResponse<R>> {
        let Menu {
            popup,
            button,
            start,
            of_row,
            stays,
        } = self;
        let (ctx, id) = (button.ctx.clone(), popup.get_id());
        let was_open = Popup::is_id_open(&ctx, id);
        let popup = match of_row {
            true => popup,
            false => super::said::popup(&button, popup),
        };
        let shown = popup.show(|ui| {
            let tall = tallest(ui);
            list(ui, tall, content)
        });
        let mut kept: Kept = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
        if !was_open && Popup::is_id_open(&ctx, id) {
            // Only a key or a screen reader presses a button with no click.
            let by_key = !ctx.input(|i| i.pointer.any_click());
            kept = Kept {
                keyboard: by_key,
                enter: by_key,
                reached: false,
            };
        }
        let mut back = was_open
            && kept.keyboard
            && shown.is_none()
            && super::said::expansion(&ctx, button.id) == Some(false);
        if let Some(shown) = &shown {
            let layer = shown.response.layer_id;
            super::theme::decor::menu(&ctx, layer, shown.response.rect);
            items(&ctx, layer);
            let menu = (layer, start, stays);
            back = keys(&ctx, id, menu, (&button, was_open), &mut kept);
        }
        let open = Popup::is_id_open(&ctx, id);
        if ctx.has_accesskit_node(button.id) {
            match of_row {
                true => {
                    ctx.accesskit_node_builder(button.id, |n| {
                        n.add_action(Action::ShowContextMenu);
                    });
                }
                false => {
                    ctx.accesskit_node_builder(button.id, |n| n.set_has_popup(HasPopup::Menu));
                    super::said::expanded(&button, open);
                }
            }
        }
        if open {
            ctx.data_mut(|d| d.insert_temp(id, kept));
        } else if was_open {
            if back {
                ctx.memory_mut(|m| m.request_focus(button.id));
            }
            ctx.data_mut(|d| d.remove::<Kept>(id));
        }
        shown
    }
}

/// Tells screen readers that the buttons of a menu are its items, and
/// that those which can be the chosen one are one of a set.
fn items(ctx: &Context, layer: LayerId) {
    let ids: Vec<Id> = ctx.viewport(|v| {
        let all = v.this_pass.widgets.get_layer(layer);
        all.map(|w| w.id).collect()
    });
    // Asking for the node of a widget that has none would make it one.
    for id in ids.into_iter().filter(|id| ctx.has_accesskit_node(*id)) {
        ctx.accesskit_node_builder(id, |n| {
            if n.role() == Role::Button {
                let one_of = n.toggled().is_some();
                n.set_role(match one_of {
                    true => Role::MenuItemRadio,
                    false => Role::MenuItem,
                });
            }
        });
    }
}

/// What the keyboard does in an open menu beyond egui's arrow keys. Says
/// whether the keyboard goes back to the button if the menu closes now.
fn keys(
    ctx: &Context,
    id: Id,
    (layer, start, stays): (LayerId, usize, bool),
    (button, was_open): (&Response, bool),
    kept: &mut Kept,
) -> bool {
    let stops: Vec<Id> = ctx.viewport(|v| {
        let all = v.this_pass.widgets.get_layer(layer);
        let stops = all.filter(|w| w.enabled && w.sense.is_focusable());
        stops.map(|w| w.id).collect()
    });
    let focused = ctx.memory(|m| m.focused());
    let inside = focused.is_some_and(|f| stops.contains(&f));
    // A menu is laid out unseen in the frame it opens, with nothing in it
    // to focus yet.
    if kept.enter && was_open {
        if let Some(first) = stops.get(start).or(stops.first()) {
            ctx.memory_mut(|m| m.request_focus(*first));
        }
        kept.enter = false;
    }
    let (key, escape, asked) = ctx.input(|i| {
        let key = i.key_pressed(Key::Enter) || i.key_pressed(Key::Space);
        let asked = |id: &Id| i.has_accesskit_action_request(*id, Action::Click);
        (key, i.key_pressed(Key::Escape), stops.iter().any(asked))
    });
    kept.keyboard |= inside || asked;
    // A pointer's click closes a menu; a key's or a screen reader's doesn't.
    let chose = !stays && (inside && key || asked);
    // Tab went on past the menu, or back past its button: it would stay
    // open with the keyboard somewhere else.
    let on_button = focused == Some(button.id);
    let left = kept.reached && focused.is_some_and(|_| !inside && !on_button);
    kept.reached |= inside || on_button;
    if chose || left {
        Popup::close_id(ctx, id);
    }
    if left {
        // The keyboard stays where Tab took it.
        kept.keyboard = false;
    }
    // A field has the keyboard whatever opened its menu. Once a pointer has
    // chosen, the button has no use for it.
    let by_pointer = stays && ctx.input(|i| i.pointer.any_click());
    kept.keyboard && !by_pointer && (inside || chose || escape)
}

/// Small muted text in a menu, starting where its items' text starts.
pub fn note(ui: &mut Ui, text: &str) -> Response {
    let x = ui.spacing().button_padding.x.round() as i8;
    let frame = Frame::new().inner_margin(Margin::symmetric(x, 0));
    // A menu's items fill its width, and a wrapped note would have its
    // words spread out to do the same.
    let note = frame.show(ui, |ui| ui.vertical(|ui| widgets::small_muted(ui, text)));
    note.inner.inner
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
