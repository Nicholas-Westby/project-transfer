//! One line of a preview's lists: a marker and a path, which opens its file
//! with a click and offers "Ignore…" while the pointer is on it.

use super::theme::{CONTROL_RADIUS, Palette};
use egui::text::LayoutJob;
use egui::{
    Align2, Color32, CursorIcon, FontId, Id, Rect, Sense, TextFormat, Ui, WidgetInfo, WidgetType,
    vec2,
};

/// Room kept at the end of every row that can be ignored, so its text
/// never reflows when the button shows.
const IGNORE_ROOM: f32 = 64.0;

/// Which part of a line was clicked.
pub(super) enum Click {
    Open,
    Ignore,
}

/// One line. An openable one opens with a click anywhere on it. An
/// ignorable one shows an "Ignore…" button at its end while the pointer is
/// on the row, drawn by hand in room kept for it, so showing it never moves
/// the text or the rows below.
pub(super) fn row(
    ui: &mut Ui,
    job: LayoutJob,
    id: Id,
    ignorable: bool,
    openable: bool,
) -> Option<Click> {
    if !ignorable && !openable {
        ui.label(job);
        return None;
    }
    let width = ui.available_width();
    let backdrop = ui.painter().add(egui::Shape::Noop);
    let text = ui
        .allocate_ui(vec2((width - IGNORE_ROOM).max(0.0), 0.0), |ui| {
            ui.label(job)
        })
        .response
        .rect;
    let rect = Rect::from_min_size(text.min, vec2(width, text.height()));
    // Added before the Ignore button, which then wins where they overlap.
    // Mouse only, like the Ignore… button: as Tab stops the lines would be
    // unseen stops, one per file, before the sheet's buttons.
    let open = openable.then(|| {
        ui.interact(rect, id.with("open"), Sense::CLICK)
            .on_hover_cursor(CursorIcon::PointingHand)
    });
    if !ui.rect_contains_pointer(rect) {
        return None;
    }
    let pal = Palette::of(ui.ctx());
    let fill = ui.visuals().widgets.inactive.weak_bg_fill;
    let shape = egui::epaint::RectShape::filled(rect.expand2(vec2(4.0, 1.0)), CONTROL_RADIUS, fill);
    ui.painter().set(backdrop, shape);
    if ignorable {
        let room = Rect::from_min_max(egui::pos2(rect.right() - IGNORE_ROOM, rect.top()), rect.max);
        let r = ui
            .interact(room, id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let color = if r.hovered() { pal.ink } else { pal.route };
        let font = FontId::proportional(13.0);
        ui.painter().text(
            room.right_center(),
            Align2::RIGHT_CENTER,
            "Ignore…",
            font,
            color,
        );
        r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Ignore…"));
        if r.clicked() {
            return Some(Click::Ignore);
        }
    }
    open.filter(|r| r.clicked()).map(|_| Click::Open)
}

/// A list line with its marker in the signal color and the text in mono.
pub(super) fn path_line(text: &str, marker: Color32, ink: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mono = FontId::monospace(13.0);
    let mut dot = TextFormat::simple(FontId::proportional(8.0), marker);
    dot.valign = egui::Align::Center;
    job.append("●  ", 0.0, dot);
    job.append(text, 0.0, TextFormat::simple(mono, ink));
    job
}
