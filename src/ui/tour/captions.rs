//! What the guide says, word by word, and how far the tour is.

use super::session::Session;
use super::stage;
use crate::ui::{said, theme::Palette};
use egui::text::{CCursor, CharIndex, LayoutJob};
use egui::{FontId, Label, Rect, Role, Sense, TextFormat, Ui, WidgetInfo, pos2, vec2};
use std::cmp::Ordering;

/// The caption, with the word that is said lit up.
pub(super) fn show(ui: &mut Ui, s: &Session) {
    let pal = Palette::of(ui.ctx());
    let small = stage::small(ui.ctx().content_rect());
    let font = FontId::proportional(if small { 14. } else { 16. });
    let caption = &s.current().clip.caption;
    let format = |color| TextFormat {
        font_id: font.clone(),
        color,
        ..Default::default()
    };
    let mut line = LayoutJob::default();
    let mut lit = None;
    let mut chars = 0;
    for (i, w) in caption.words.iter().enumerate() {
        if i > 0 {
            line.append(" ", 0., format(pal.ink));
            chars += 1;
        }
        let end = chars + w.w.chars().count();
        let now = s.seconds > 0. && (w.s..w.e).contains(&s.seconds);
        if now {
            lit = Some((chars, end));
        }
        line.append(
            &w.w,
            0.,
            format(if now { pal.primary.text } else { pal.ink }),
        );
        chars = end;
    }
    debug_assert_eq!(line.text, caption.script);
    // Room for the longest of its captions, so that the buttons under it
    // stay where they are from step to step.
    let wide = ui.available_width();
    let tall = |text: &str| {
        let text = text.to_owned();
        ui.fonts_mut(|f| f.layout(text, font.clone(), pal.ink, wide).size().y)
    };
    let scripts = s.steps.iter().map(|(_, step)| &step.clip.caption.script);
    let tallest = scripts.map(|t| tall(t)).fold(0., f32::max);
    let r = ui
        .scope(|ui| {
            ui.set_min_height(tallest);
            let label = Label::new(line).wrap().selectable(false);
            let (at, galley, r) = label.layout_in_ui(ui);
            if let Some((from, to)) = lit {
                let place = |index, prefer_next_row| {
                    galley.pos_from_cursor(CCursor {
                        index: CharIndex(index),
                        prefer_next_row,
                    })
                };
                let word = place(from, true).union(place(to, false));
                let word = word.translate(at.to_vec2()).expand2(vec2(2., 1.));
                ui.painter().rect_filled(word, 4, pal.primary.fill);
            }
            ui.painter().galley(at, galley, pal.ink);
            r
        })
        .inner;
    // One stable sentence to a screen reader: only the paint goes by words.
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, &caption.script));
    said::polite(ui, &r);
}

/// A bar for each step, filled as far as it is said.
pub(super) fn progress(ui: &mut Ui, s: &Session) {
    let pal = Palette::of(ui.ctx());
    ui.add_space(2.);
    let size = vec2(ui.available_width(), 5.);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let gap = 4.;
    let wide = (rect.width() + gap) / s.steps.len() as f32;
    for i in 0..s.steps.len() {
        let left = rect.left() + wide * i as f32;
        let bar = Rect::from_min_size(pos2(left, rect.top()), vec2(wide - gap, 4.));
        let part = match i.cmp(&s.index) {
            Ordering::Less => 1.,
            Ordering::Greater => 0.,
            Ordering::Equal => s.seconds / s.current().clip.duration(),
        };
        ui.painter()
            .rect_filled(bar, 2, pal.outline.gamma_multiply(0.45));
        if part > 0. {
            let done = bar.with_max_x(left + part * bar.width());
            ui.painter().rect_filled(done, 2, pal.route);
        }
    }
}
