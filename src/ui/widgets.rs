//! Small building blocks shared by the screens, so buttons and text look the
//! same everywhere.

pub use super::links::{frameless, frameless_if, icon_button, quiet};
use super::theme::decor;
use super::theme::{Palette, semibold};
use super::tips::Tips as _;
use egui::{
    Atom, Button, Color32, CornerRadius, FontId, IdSalt, Margin, Response, RichText, Role, Sense,
    Stroke, TextEdit, TextStyle, TextWrapMode, Ui, Vec2, WidgetInfo, WidgetText, vec2,
};
use std::path::Path;

#[path = "fills.rs"]
mod fills;
pub use fills::{danger, filled, glowing, primary, with_fill};

/// A quiet "more" button for a row's menu, drawn as three dots.
pub fn more_button(ui: &mut Ui, label: &str) -> Response {
    let pal = Palette::of(ui.ctx());
    let (rect, r) = ui.allocate_exact_size(Vec2::new(28.0, 22.0), Sense::click());
    if r.hovered() || r.has_focus() {
        let radius = super::theme::form(ui.ctx()).radius;
        ui.painter()
            .rect_filled(rect, CornerRadius::same(radius), pal.hover);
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
/// column, in the colour warnings have in the activity list. `Backticked`
/// names are set in mono.
pub fn caution(ui: &mut Ui, text: &str) -> Response {
    let c = Palette::of(ui.ctx()).changed;
    ui.add(egui::Label::new(super::preview_view::small_ticks(text, c)).wrap())
}

/// `name` to stand in a text as code. Were one of its characters the mark
/// of code, the rest of it would read as the app's own words.
pub fn code(name: &str) -> String {
    format!("`{}`", name.replace('`', "'"))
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

/// `mono` as small as small text. With `small()` after it, `mono` would be
/// in the body's font: each of them sets the whole style.
pub fn small_mono(text: impl Into<String>) -> RichText {
    let small = RichText::new(text.into()).small();
    small.family(egui::FontFamily::Monospace)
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
    let under = decor::reserve(ui);
    let r = ui.label(RichText::new(text).font(FontId::new(15.0, semibold())));
    super::said::heading(ui, &r, text, 2);
    decor::heading(ui, under, r.rect);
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
    // Not the badge's fill: some looks tell a tag apart by its colour.
    let badge = pal.tag;
    let form = super::theme::form(ui.ctx());
    let mut frame = egui::Frame::new()
        .fill(badge.fill)
        .corner_radius(CornerRadius::same(form.radius))
        .inner_margin(egui::Margin::symmetric(BADGE_PAD, 1));
    // Where every control is outlined, a badge is too.
    if form.heavy {
        let w = super::theme::visuals::widths(&form, ui.ctx().pixels_per_point())[0];
        frame = frame.stroke(Stroke::new(w, pal.ink));
    }
    frame
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(badge.text))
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

/// A button that opens a menu, with the mark of one at its end.
pub(super) fn dropdown(ui: &mut Ui, text: RichText, framed: bool) -> Response {
    let muted = Palette::of(ui.ctx()).muted();
    let mark = Atom::custom(IdSalt::new("menu chevron"), vec2(9.0, 7.0));
    let button = Button::new((text, mark)).truncate();
    let r = match framed {
        true => ui.add(button),
        false => frameless(ui, button),
    };
    let pad = match framed {
        true => ui.spacing().button_padding.x,
        false => 0.0,
    };
    let at = egui::pos2(r.rect.right() - pad - 3.5, r.rect.center().y);
    chevron(ui, at, true, muted);
    r
}

#[cfg(test)]
#[path = "widgets_tests.rs"]
mod tests;
