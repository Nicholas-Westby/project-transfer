//! Where a scrolling area's bar stands, and how it looks. It keeps clear of
//! what scrolls by more than a lit link reaches past its text
//! (`links::REACH`). An area that fills a sheet or a card has its bar in the
//! margin there: what scrolls is as wide with a bar as without one, and ends
//! where what is under it ends, such as the sheet's buttons.

use super::theme::{self, Palette};
use egui::scroll_area::ScrollAreaOutput;
use egui::{Margin, Rect, ScrollArea, Style, Ui, UiBuilder, vec2};
use std::sync::Arc;

/// How much of the margin an area shows on either side of what it scrolls:
/// once it scrolls sideways egui cuts off what is outside it, such as the
/// box of a lit link.
const PAST: i8 = 10;
/// How far from that its bar stands.
const APART: f32 = 2.0;

/// A scrolling area, and whether its bar stands in the margin round it.
pub struct Area {
    area: ScrollArea,
    in_margin: bool,
}

impl From<ScrollArea> for Area {
    fn from(area: ScrollArea) -> Area {
        let in_margin = false;
        Area { area, in_margin }
    }
}

/// `area` with its bar in the margin round it, which is 24 points or more.
pub fn in_margin(area: ScrollArea) -> Area {
    let in_margin = true;
    Area { area, in_margin }
}

impl Area {
    pub(super) fn map(self, change: impl FnOnce(ScrollArea) -> ScrollArea) -> Area {
        let area = change(self.area);
        Area { area, ..self }
    }
}

/// What is inside a scrolling area gets the style it had outside.
pub(super) struct Inside {
    style: Arc<Style>,
    /// How wide what scrolls is, where that isn't all of the area.
    column: Option<f32>,
}

impl Inside {
    pub(super) fn enter(&self, ui: &mut Ui) {
        ui.set_style(self.style.clone());
        if let Some(width) = self.column {
            ui.set_max_width(width);
        }
    }
}

/// An area once it is drawn.
pub(super) struct Drawn<R> {
    pub out: ScrollAreaOutput<R>,
    /// What scrolls, with the bars that aren't in the margin.
    pub all: Rect,
    /// How wide its content can be before it has to scroll sideways.
    pub room: f32,
}

/// Has `show` draw `area`, with scroll bars whose handle stands out 3:1
/// from its track: egui draws a handle in a control's fill, which barely
/// differs from the ground the track is.
pub(super) fn draw<R>(
    ui: &mut Ui,
    area: Area,
    show: impl FnOnce(&mut Ui, ScrollArea, &Inside) -> ScrollAreaOutput<R>,
) -> Drawn<R> {
    let given = ui.available_rect_before_wrap();
    let past = f32::from(PAST);
    let (max, area) = match area.in_margin {
        true => {
            let end = past + APART + ui.spacing().scroll.bar_width;
            let max = Rect::from_min_max(given.min - vec2(past, 0.0), given.max + vec2(end, 0.0));
            (max, area.area.content_margin(Margin::symmetric(PAST, 0)))
        }
        false => (given, area.area),
    };
    let in_margin = max != given;
    let inside = Inside {
        style: ui.style().clone(),
        column: in_margin.then(|| given.width()),
    };
    let mut part = ui.new_child(UiBuilder::new().max_rect(max).layout(*ui.layout()));
    if in_margin {
        part.spacing_mut().scroll.bar_inner_margin = APART;
    }
    let pal = Palette::of(ui.ctx());
    let w = &mut part.visuals_mut().widgets;
    w.inactive.bg_fill = pal.outline;
    w.hovered.bg_fill = theme::mix(pal.outline, pal.ink, 0.3);
    w.active.bg_fill = pal.route;
    let out = show(&mut part, area, &inside);
    let (mut all, mut room) = (part.min_rect(), out.inner_rect.width());
    if in_margin {
        all = Rect::from_x_y_ranges(given.x_range(), all.y_range());
        room = given.width() + 2.0 * past;
    }
    ui.advance_cursor_after_rect(all);
    Drawn { out, all, room }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{links, scroll};
    use egui::{Shape, pos2};

    /// The column the area had to itself, what was inside it (its room and
    /// what cuts it off) and its upright bar, for `lines` lines `wide`
    /// points wide.
    fn shown(
        area: fn(ScrollArea) -> Area,
        lines: usize,
        wide: f32,
    ) -> (Rect, [Rect; 2], Vec<Rect>) {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(500.0, 300.0));
        let input = || egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut seen = (Rect::NOTHING, [Rect::NOTHING; 2]);
        let mut bars = Vec::new();
        // A bar shows from the frame after the one that finds it is needed.
        for _ in 0..4 {
            let mut out = ctx.run_ui(input(), |ui| {
                // With a margin round it, as in a sheet.
                let mut ui = ui.new_child(UiBuilder::new().max_rect(screen.shrink(50.0)));
                let area = area(
                    ScrollArea::vertical()
                        .max_height(200.0)
                        .auto_shrink([false, true]),
                );
                let column = ui.available_rect_before_wrap();
                let inner = scroll::show(&mut ui, area, |ui| {
                    for _ in 0..lines {
                        ui.allocate_space(vec2(wide, 20.0));
                    }
                    [ui.max_rect(), ui.clip_rect()]
                });
                seen = (column, inner.inner);
            });
            out.textures_delta.clear();
            let rects = out.shapes.into_iter().filter_map(|s| match s.shape {
                Shape::Rect(r) if r.rect.height() > 20.0 => Some(r.rect),
                _ => None,
            });
            bars = rects.filter(|r| (r.width() - 6.0).abs() < 0.1).collect();
        }
        (seen.0, seen.1, bars)
    }

    #[test]
    fn a_bar_in_the_margin_takes_no_room_from_what_scrolls() {
        for lines in [2, 40] {
            let (column, [inside, _], bars) = shown(in_margin, lines, 50.0);
            assert_eq!(!bars.is_empty(), lines == 40, "{bars:?}");
            assert_eq!(inside.x_range(), column.x_range(), "{lines} lines");
        }
    }

    #[test]
    fn a_bar_stands_clear_of_a_lit_link_at_the_end_of_a_line() {
        for area in [in_margin, Area::from] {
            let (_, [inside, _], bars) = shown(area, 40, 50.0);
            let bar = bars.first().expect("a bar");
            let lit = inside.right() + links::REACH;
            assert!(bar.left() >= lit + 1.0, "{bar:?} after {lit}");
            assert!(bar.left() < lit + 12.0, "{bar:?} far from {lit}");
        }
    }

    /// Text that scrolls sideways is cut off, but not where a lit link at
    /// either end of a line reaches.
    #[test]
    fn an_area_that_scrolls_sideways_leaves_a_lit_link_whole() {
        let (column, [_, clip], _) = shown(in_margin, 40, 700.0);
        let lit = column.expand2(vec2(links::REACH, 0.0));
        assert!(clip.left() <= lit.left(), "{clip:?} {lit:?}");
        assert!(clip.right() >= lit.right(), "{clip:?} {lit:?}");
        assert!(clip.right() < lit.right() + 20.0, "it scrolls: {clip:?}");
    }
}
