//! Where two pictures differ: one of them, dimmed, with every part that
//! differs lit up by how much it does, and a box round each place.

use super::two::Two;
use super::{paint, words};
use crate::pictures::heat;
use crate::ui::theme::Palette;
use crate::ui::{said, widgets};
use egui::epaint::Mesh;
use egui::{Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

/// How far outside a place its box is, and how wide one is at least, so
/// that a single pixel is found.
const ROUND: f32 = 4.0;
const LEAST: f32 = 18.0;
/// About how wide the legend is.
pub(super) const LEGEND: f32 = 180.0;

/// Draws what differs between `two` in `all`.
pub(super) fn show(ui: &Ui, two: &Two<'_>, all: Rect) {
    let Some(found) = two.compared else {
        return;
    };
    paint(ui.painter(), &found.heat, all, 0);
    let border = Stroke::new(1.0, Palette::of(ui.ctx()).border());
    ui.painter()
        .rect_stroke(all, 0.0, border, StrokeKind::Outside);
    let [wide, high] = found.size.map(|side| side.max(1) as f32);
    let scale = all.size() / vec2(wide, high);
    let room = all.expand(super::MARGIN - 2.0);
    for place in &found.places {
        let at = |[x, y]: [usize; 2]| all.min + vec2(x as f32, y as f32) * scale;
        let around = Rect::from_min_max(at(place.min), at(place.max)).expand(ROUND);
        let size = around.size().max(egui::Vec2::splat(LEAST));
        let box_ = Rect::from_center_size(around.center(), size).intersect(room);
        // Light, on dark: it is seen over whatever is lit up in it.
        for (wide, color) in [(4.0, Color32::from_black_alpha(190)), (1.5, Color32::WHITE)] {
            let line = Stroke::new(wide, color);
            let radius = CornerRadius::same(4);
            ui.painter()
                .rect_stroke(box_, radius, line, StrokeKind::Middle);
        }
    }
    let said = format!(
        "Where the two differ. {}",
        words::differs(two.pictures, two.compared, two.same)
    );
    super::named(ui, all, "what differs", &said);
}

/// What the colours stand for.
pub(super) fn legend(ui: &mut Ui) {
    widgets::small_muted(ui, "Slight");
    let (rect, r) = ui.allocate_exact_size(vec2(72.0, 10.0), Sense::hover());
    let mut mesh = Mesh::default();
    let steps = 24;
    for i in 0..=steps {
        let part = i as f32 / steps as f32;
        let x = rect.left() + rect.width() * part;
        for y in [rect.top(), rect.bottom()] {
            mesh.colored_vertex(pos2(x, y), heat::color(part));
        }
        if i > 0 {
            let at = 2 * i as u32;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at, at + 1);
        }
    }
    ui.painter().add(mesh);
    said::label(&r, "to");
    widgets::small_muted(ui, "Strong");
}
