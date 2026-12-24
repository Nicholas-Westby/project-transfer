//! egui's style for a look: its palette as egui's colours, and what else a
//! look changes about how controls are drawn (`Form`).

use super::{Look, Palette, semibold, title_style};
use egui::{CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Vec2};

pub use super::forms::{Form, form, shadows};

/// How wide the outline under the pointer is: the accent at 1.5 physical
/// pixels at least, in whole points.
fn hover_width(ppp: f32) -> f32 {
    if ppp >= 1.5 { 1.0 } else { 2.0 }
}

/// A control's outline at rest, under the pointer and with the keyboard
/// or pressed: the last a point wider than the one under the pointer at
/// every density, so the keyboard's ring is never taken for the pointer
/// and a press shows. A heavy look's are one width of whole pixels
/// throughout, so they are crisp at every density and never move what is
/// beside them; it rings the keyboard's control itself (`decor::finish`).
pub fn widths(f: &Form, ppp: f32) -> [f32; 3] {
    match f.heavy {
        true => [super::decor::pixels::whole(f.outline, ppp); 3],
        false => {
            let hover = hover_width(ppp).max(f.outline);
            [f.outline, hover, f.ring.max(hover + 1.0)]
        }
    }
}

fn visuals(look: Look, ppp: f32) -> egui::Visuals {
    let p: &Palette = super::palettes::of(look);
    let f = form(look);
    let [rest, hover, ring] = widths(&f, ppp);
    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let radius = CornerRadius::same(f.radius);
    v.panel_fill = p.ground;
    v.window_fill = p.surface;
    // Menus and tooltips: a sheet sets its own edge (`dialogs::sheet_frame`).
    v.window_stroke = Stroke::new(edge(&f, ppp), p.menu_edge);
    v.window_corner_radius = CornerRadius::same(f.sheet_radius);
    v.menu_corner_radius = radius;
    v.window_shadow = f.sheet_shadow;
    v.popup_shadow = f.menu_shadow;
    v.hyperlink_color = p.route;
    v.selection.bg_fill = p.selection;
    // The colour of chosen buttons' and selected text, and a focused
    // field's outline, as wide as the ring other controls get.
    v.selection.stroke = Stroke::new(ring, p.ink);
    v.faint_bg_color = super::mix(p.surface, p.ink, 0.03);
    // Behind scroll bars and progress bars, and fields without a fill.
    v.extreme_bg_color = p.ground;
    v.text_edit_bg_color = Some(p.field);
    v.code.bg_color = p.field;
    v.warn_fg_color = p.changed;
    v.error_fg_color = p.removed;
    // egui paints field hints in this color, whatever the hint asks for.
    v.weak_text_color = Some(p.faint());
    v.text_cursor.stroke = Stroke::new(2.0, p.route);
    v.text_cursor.blink = false;
    // Every button shows it can be clicked, not only the frameless ones.
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.surface;
    w.noninteractive.weak_bg_fill = p.surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border());
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.ink);
    w.noninteractive.corner_radius = radius;
    // A fill that can hardly move under the pointer would hide that it
    // is there, so the outline turns the accent then, in every look.
    for (state, fill, stroke) in [
        (&mut w.inactive, p.control, Stroke::new(rest, p.outline)),
        (&mut w.hovered, p.hover, Stroke::new(hover, p.route)),
        // Pressed and keyboard-focused widgets share this, so the focus
        // ring is Route.
        (&mut w.active, p.press, Stroke::new(ring, p.route)),
        (&mut w.open, p.open, Stroke::new(rest, p.outline)),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = stroke;
        state.fg_stroke = Stroke::new(1.0, p.ink);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
    v
}

/// How wide a sheet's edge is: whole pixels in a heavy look.
pub fn edge(f: &Form, ppp: f32) -> f32 {
    match f.heavy {
        true => super::decor::pixels::whole(f.edge, ppp),
        false => f.edge,
    }
}

/// The whole style of `look`, for a screen of `ppp` pixels per point.
pub fn style(look: Look, ppp: f32) -> egui::Style {
    let mut style = egui::Style {
        visuals: visuals(look, ppp),
        ..Default::default()
    };
    let prop = |size| FontId::new(size, FontFamily::Proportional);
    let title = match look {
        Look::GreenScreen => FontFamily::Monospace,
        _ => semibold(),
    };
    style.text_styles = [
        (TextStyle::Small, prop(12.0)),
        (TextStyle::Body, prop(14.0)),
        (TextStyle::Button, prop(14.0)),
        (TextStyle::Heading, FontId::new(20.0, title.clone())),
        (
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
        (title_style(), FontId::new(24.0, title)),
    ]
    .into();
    let s = &mut style.spacing;
    s.item_spacing = Vec2::new(8.0, 6.0);
    s.button_padding = Vec2::new(12.0, 5.0);
    // As high as a button's text and padding, so that links, tick boxes and
    // buttons on one row are one height, lit or not.
    s.interact_size.y = 27.0;
    s.window_margin = Margin::same(24);
    s.menu_margin = Margin::same(6);
    s.icon_width = 16.0;
    s.icon_width_inner = 9.0;
    s.text_edit_width = 320.0;
    // Solid bars take their own room and show whenever content overflows,
    // so a clipped list always looks scrollable.
    s.scroll = egui::style::ScrollStyle::solid();
    // Past the box of a lit link at the end of a line.
    s.scroll.bar_inner_margin = crate::ui::links::REACH + 2.0;
    // A list stops at its end, as it did before egui could pull one past it.
    s.scroll.kinetic.rubber_band = false;
    // egui fades a clipped end in the frame's plain fill, which across a
    // drawing shows as a band of flat colour; the solid bar says enough.
    if look.draws() {
        s.scroll.fade.strength = 0.0;
    }
    // Nothing on screen moves by itself.
    style.animation_time = 0.0;
    style
}
