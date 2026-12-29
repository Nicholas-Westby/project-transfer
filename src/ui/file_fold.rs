//! The row over a long stretch of a line that is the same in both copies,
//! which opens and shuts it.

use super::file_layout::Fold;
use super::file_line::{Gutter, PAD, ROW, font, rule};
use super::focus::{self, Ring};
use super::said;
use super::theme::Palette;
use crate::units::count;
use egui::collapsing_header::paint_default_icon;
use egui::{Align2, CursorIcon, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2};

/// How wide the triangle is that shows whether the stretch is open.
const ARROW: f32 = 12.0;

/// Draws the row, `width` wide, for a stretch of line `number`, which
/// `differs` elsewhere or doesn't. `control` says whether it opens and shuts
/// the stretch: that is the one in the copy on the left, and the other says
/// the same beside it. Returns whether it was asked to.
pub(super) fn draw(
    ui: &mut Ui,
    fold: &Fold,
    (number, differs): (usize, bool),
    gutter: &Gutter,
    width: f32,
    control: bool,
) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
    let pal = Palette::of(ui.ctx());
    if differs {
        rule(ui, rect, gutter);
    }
    let words = format!("{} characters the same", count(fold.characters));
    let name = format!("{words} in line {number}");
    // In sight while the text scrolls sideways, as the numbers are.
    let left = rect.left().max(ui.clip_rect().left()) + gutter.width;
    let middle = rect.center().y;
    let text = ui.painter().layout_no_wrap(words, font(), pal.muted());
    let start = pos2(left + ARROW + PAD / 2.0, middle);
    let at = Align2::LEFT_CENTER.anchor_size(start, text.size());
    let id = ui.unique_id().with(("the same", fold.key));
    if !control {
        ui.painter().galley(at.min, text, pal.muted());
        let r = ui.interact(at, id, Sense::hover());
        said::label(&r, &name);
        return false;
    }
    // Within its row: there is text right over it and under it.
    let lit = Rect::from_x_y_ranges(
        left - PAD / 2.0..=at.right() + PAD,
        rect.top() + 1.0..=rect.bottom() - 1.0,
    );
    let r = ui
        .interact(lit, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
    said::expanded(&r, fold.open);
    focus::note_as(ui, id, lit, Ring::Own);
    let arrow = Rect::from_center_size(pos2(left + ARROW / 2.0, middle), vec2(ARROW, ARROW));
    let turned = if fold.open { 1.0 } else { 0.0 };
    paint_default_icon(ui, turned, &r.clone().with_new_rect(arrow));
    let ink = match r.hovered() || r.has_focus() {
        true => pal.ink,
        false => pal.muted(),
    };
    ui.painter()
        .galley_with_override_text_color(at.min, text, ink);
    if r.has_focus() {
        focus::around(ui, lit);
    }
    let asked = said::expansion(ui.ctx(), id).is_some_and(|open| open != fold.open);
    r.clicked() || asked
}
