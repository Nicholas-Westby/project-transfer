//! Direction marks on the three transfer actions. They take no room at
//! all if even one of the labels would wrap to accommodate its mark.

use super::super::theme::Paint;
use crate::model::TransferKind;
use egui::{Atom, Button, IdSalt, Response, RichText, Shape, Stroke, TextWrapMode, Ui, Vec2, vec2};

const SIZE: f32 = 14.0;
const GAP: f32 = 6.0;
/// Leave a point for each edge of a column to round inwards.
pub(super) const ROOM: f32 = SIZE + GAP + 2.0;

pub(super) fn show(
    ui: &mut Ui,
    label: &str,
    paint: Paint,
    height: f32,
    mark: Option<TransferKind>,
) -> Response {
    let label = RichText::new(label)
        .font(super::super::theme::action_font())
        .color(paint.text);
    let size = vec2(ui.available_width(), height);
    let Some(kind) = mark else {
        return ui.add_sized(size, Button::new(label).wrap_mode(TextWrapMode::Wrap));
    };
    let id = IdSalt::new("direction");
    let icon = Atom::custom(id, Vec2::splat(SIZE));
    let button = Button::new((icon, label)).gap(GAP);
    ui.add_sized(size, |ui: &mut Ui| {
        let laid = button.atom_ui(ui);
        if let Some(rect) = laid.rect(id) {
            let at = rect.center();
            let line = Stroke::new(1.65, paint.text);
            let path = |points: &[(f32, f32)]| {
                let points = points.iter().map(|&(x, y)| at + vec2(x, y)).collect();
                ui.painter().add(Shape::line(points, line));
            };
            match kind {
                TransferKind::Sync => {
                    path(&[(-6.0, -3.0), (6.0, -3.0), (2.5, -6.5)]);
                    path(&[(6.0, 3.0), (-6.0, 3.0), (-2.5, 6.5)]);
                }
                // The arrows of the project list: out to the right, in
                // from there to the left.
                TransferKind::Push | TransferKind::Pull => {
                    let way = match kind {
                        TransferKind::Push => 1.0,
                        _ => -1.0,
                    };
                    path(&[(-6.0 * way, 0.0), (6.0 * way, 0.0)]);
                    path(&[(1.5 * way, -4.5), (6.0 * way, 0.0), (1.5 * way, 4.5)]);
                }
            }
        }
        laid.response
    })
}
