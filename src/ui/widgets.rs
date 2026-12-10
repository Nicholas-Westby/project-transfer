//! Small building blocks shared by the screens, so buttons and text look the
//! same everywhere.

pub use super::links::{frameless, frameless_if, icon_button, quiet};
use super::theme::{CONTROL_RADIUS, FOCUS_RING, Palette, mix, semibold};
use super::tips::Tips as _;
use egui::{
    Button, Color32, CornerRadius, FontId, Margin, Response, RichText, Role, Sense, Stroke,
    TextEdit, TextStyle, TextWrapMode, Ui, Vec2, WidgetInfo, WidgetText,
};
use std::path::Path;

/// A filled button in `fill` for the main action of a view or dialog.
pub fn filled(ui: &mut Ui, enabled: bool, text: &str, fill: Color32, tall: bool) -> Response {
    let pal = Palette::of(ui.ctx());
    let mut b = Button::new(RichText::new(text).color(pal.on_fill()).strong())
        .corner_radius(CornerRadius::same(CONTROL_RADIUS));
    if tall {
        b = b.min_size(Vec2::new(0.0, 36.0));
    }
    with_fill(ui, fill, |ui| ui.add_enabled(enabled, b))
}

/// Runs `add` with buttons filled in `rest`, a shade further from it under
/// the pointer and further still while pressed. A fill set on a button
/// itself stays the same in every state, so it never showed a hover.
pub fn with_fill<R>(ui: &mut Ui, rest: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let pal = Palette::of(ui.ctx());
    let (hover, press) = if rest.a() == 0 {
        let shade = |a| match pal.dark {
            true => Color32::from_white_alpha(a),
            false => Color32::from_black_alpha(a),
        };
        (shade(14), shade(26))
    } else {
        let toward = if pal.dark {
            Color32::WHITE
        } else {
            Color32::BLACK
        };
        (mix(rest, toward, 0.14), mix(rest, toward, 0.24))
    };
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        // A disabled button draws with these too, faded.
        for (state, fill) in [
            (&mut w.noninteractive, rest),
            (&mut w.inactive, rest),
            (&mut w.hovered, hover),
            (&mut w.active, press),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::NONE;
        }
        // Keyboard focus shares the pressed look; keep it visible.
        w.active.bg_stroke = Stroke::new(FOCUS_RING, pal.ink);
        add(ui)
    })
    .inner
}

pub fn primary(ui: &mut Ui, text: &str) -> Response {
    let route = Palette::of(ui.ctx()).route;
    filled(ui, true, text, route, false)
}

pub fn danger(ui: &mut Ui, text: &str) -> Response {
    let removed = Palette::of(ui.ctx()).removed;
    filled(ui, true, text, removed, false)
}

/// A quiet "more" button for a row's menu, drawn as three dots.
pub fn more_button(ui: &mut Ui, label: &str) -> Response {
    let pal = Palette::of(ui.ctx());
    let (rect, r) = ui.allocate_exact_size(Vec2::new(28.0, 22.0), Sense::click());
    if r.hovered() || r.has_focus() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(CONTROL_RADIUS), pal.border());
    }
    super::focus::ring(ui, &r, rect);
    let color = if r.hovered() { pal.ink } else { pal.muted() };
    for dx in [-6.0, 0.0, 6.0] {
        ui.painter()
            .circle_filled(rect.center() + Vec2::new(dx, 0.0), 1.6, color);
    }
    let label = label.to_string();
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
    r.tip("More")
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn muted(ui: &mut Ui, text: impl Into<String>) -> Response {
    let c = Palette::of(ui.ctx()).muted();
    ui.label(RichText::new(text.into()).color(c))
}

pub fn small_muted(ui: &mut Ui, text: impl Into<String>) -> Response {
    let c = Palette::of(ui.ctx()).muted();
    ui.label(RichText::new(text.into()).small().color(c))
}

/// `small_muted` with its text hung on its right edge, as a row laid out
/// from the right hangs it: a label's room is rounded, its text is not,
/// so which edge holds it shows by a pixel.
pub fn small_muted_from_right(ui: &mut Ui, text: impl Into<String>) -> Response {
    let c = Palette::of(ui.ctx()).muted();
    let text = RichText::new(text.into()).small().color(c);
    ui.add(egui::Label::new(text).halign(egui::Align::RIGHT))
}

pub fn colored(ui: &mut Ui, text: impl Into<String>, color: Color32) -> Response {
    ui.label(RichText::new(text.into()).color(color))
}

/// An inline error under the field it is about, wrapped to the column and
/// said at once (`said::error_of` ties it to its field).
pub fn error_text(ui: &mut Ui, text: &str) -> Response {
    let c = Palette::of(ui.ctx()).removed;
    let r = ui.add(egui::Label::new(RichText::new(text).color(c)).wrap());
    super::said::error(ui, &r);
    r
}

/// A small note on something its reader may not expect, wrapped to the
/// column, in the colour warnings have in the activity list.
pub fn caution(ui: &mut Ui, text: &str) -> Response {
    let c = Palette::of(ui.ctx()).changed;
    ui.add(egui::Label::new(RichText::new(text).small().color(c)).wrap())
}

/// A text field as close-fitting as egui drew one up to 0.36. Since 0.37 it
/// pads a field like a button and makes it as tall, which the sheets were not
/// laid out for.
pub fn field(ui: &mut Ui, edit: TextEdit<'_>) -> Response {
    let button_height = std::mem::replace(&mut ui.spacing_mut().interact_size.y, 0.0);
    let r = ui.add(edit.margin(Margin::symmetric(4, 2)));
    ui.spacing_mut().interact_size.y = button_height;
    r
}

/// Placeholder text for an empty field: "e.g. …". egui draws it in the
/// faint `weak_text_color` the theme sets.
pub fn hint(text: &str) -> RichText {
    RichText::new(format!("e.g. {text}"))
}

pub fn mono(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).monospace()
}

/// How wide `text` is on one line, to make room for it before it is drawn.
pub fn text_width(ui: &Ui, text: impl Into<WidgetText>) -> f32 {
    text.into()
        .into_galley(
            ui,
            Some(TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Body,
        )
        .size()
        .x
}

/// A section heading inside a view: body size, semibold, a heading of the
/// second level to a screen reader.
pub fn section(ui: &mut Ui, text: &str) -> Response {
    let r = ui.label(RichText::new(text).font(FontId::new(15.0, semibold())));
    super::said::heading(ui, &r, text, 2);
    r
}

/// A sheet's or a project's title: a heading of the first level.
pub fn heading(ui: &mut Ui, text: impl Into<RichText>) -> Response {
    let text = text.into();
    let said = text.text().to_owned();
    let r = ui.heading(text);
    super::said::heading(ui, &r, &said, 1);
    r
}

/// The online dot, drawn rather than typed so it looks the same in every font.
pub fn dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

/// Two opposed arrows between this computer and the peer. Drawn, because
/// the bundled fonts have no ⇄.
pub fn swap_glyph(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(22.0, 16.0), Sense::hover());
    let p = ui.painter();
    let stroke = egui::Stroke::new(1.6, color);
    let (l, r) = (rect.left() + 2.0, rect.right() - 2.0);
    let (top, bottom) = (rect.center().y - 3.5, rect.center().y + 3.5);
    p.line_segment([egui::pos2(l, top), egui::pos2(r, top)], stroke);
    p.line_segment([egui::pos2(r - 4.0, top - 3.5), egui::pos2(r, top)], stroke);
    p.line_segment([egui::pos2(r - 4.0, top + 3.5), egui::pos2(r, top)], stroke);
    p.line_segment([egui::pos2(l, bottom), egui::pos2(r, bottom)], stroke);
    p.line_segment(
        [egui::pos2(l + 4.0, bottom - 3.5), egui::pos2(l, bottom)],
        stroke,
    );
    p.line_segment(
        [egui::pos2(l + 4.0, bottom + 3.5), egui::pos2(l, bottom)],
        stroke,
    );
}

/// A small filled triangle pointing down (open) or right (closed),
/// centred on `at`.
pub fn chevron(ui: &Ui, at: egui::Pos2, open: bool, color: Color32) {
    let s = 3.5;
    let pts = if open {
        vec![
            at + Vec2::new(-s, -s * 0.6),
            at + Vec2::new(s, -s * 0.6),
            at + Vec2::new(0.0, s * 0.8),
        ]
    } else {
        vec![
            at + Vec2::new(-s * 0.6, -s),
            at + Vec2::new(s * 0.8, 0.0),
            at + Vec2::new(-s * 0.6, s),
        ]
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
}

/// Room on each side of a badge's text.
pub const BADGE_PAD: i8 = 6;

/// A small rounded tag whose words say all there is, such as "Shared" in
/// the editor of a shared command. One with more to say is `tips::badge`.
pub fn badge(ui: &mut Ui, text: &str) -> Response {
    let pal = Palette::of(ui.ctx());
    egui::Frame::new()
        .fill(pal.route_tint())
        .corner_radius(CornerRadius::same(CONTROL_RADIUS))
        .inner_margin(egui::Margin::symmetric(BADGE_PAD, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(pal.route))
        })
        .inner
}

pub fn plural(n: u64, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// "just now", "3 min ago", "2 hours ago", "yesterday", "4 days ago".
pub fn ago(now_ms: i64, then_ms: i64) -> String {
    // The other computer's clock can say anything.
    let secs = now_ms.saturating_sub(then_ms).max(0) / 1000;
    match secs {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", secs / 60),
        3600..86_400 => match secs / 3600 {
            1 => "1 hour ago".into(),
            h => format!("{h} hours ago"),
        },
        86_400..172_800 => "yesterday".into(),
        _ => format!("{} days ago", secs / 86_400),
    }
}

/// Paths under the home folder start with `~`, as people read them.
pub fn display_path(p: &Path) -> String {
    if let Some(home) = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf())
        && let Ok(rest) = p.strip_prefix(&home)
        && !home.as_os_str().is_empty()
    {
        if rest.as_os_str().is_empty() {
            return "~".into();
        }
        let sep = std::path::MAIN_SEPARATOR;
        return format!("~{sep}{}", rest.display());
    }
    p.display().to_string()
}

/// What people call the computer they sit at; Linux computers have no
/// such name of their own.
pub fn this_computer() -> &'static str {
    match crate::model::Os::current() {
        crate::model::Os::Windows => "this PC",
        crate::model::Os::MacOs => "this Mac",
        crate::model::Os::Linux => "this computer",
    }
}

#[cfg(test)]
#[path = "widgets_tests.rs"]
mod tests;
