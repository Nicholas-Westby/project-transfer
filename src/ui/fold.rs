//! A heading that folds what stands under it, such as a group of commands
//! or of projects: the mark that says whether it is open, the title, and
//! while it is folded how much it holds.

use super::theme::{decor, semibold};
use super::{compact, focus, said, widgets};
use egui::text::LayoutJob;
use egui::{Atom, Button, Color32, FontId, IdSalt, Rect, Response, RichText};
use egui::{TextFormat, TextStyle, Ui, Vec2, pos2, vec2};

/// The least height of a heading, which a shaky hand still meets.
pub(super) const TALL: f32 = 26.0;

/// Room around the words of a heading, and the mark before them.
const PAD: Vec2 = vec2(4.0, 3.0);
const MARK: f32 = 9.0;

pub(super) struct Heading<'a> {
    pub title: &'a str,
    pub size: f32,
    pub color: Color32,
    /// What it holds, such as "2 commands": always said, and shown while
    /// it is folded. The first in the secondary colour.
    pub holds: Vec<(String, Color32)>,
    pub folded: bool,
    /// Where it is, said of one that the window has twice.
    pub place: Option<&'a str>,
}

/// Where the title of a heading begins, for one that folds nothing.
pub(super) fn before_title(ui: &Ui) -> f32 {
    PAD.x + MARK + ui.spacing().icon_spacing
}

/// Draws `h`. Returns it, and whether it is to fold or to open now.
pub(super) fn heading(ui: &mut Ui, h: &Heading<'_>) -> (Response, bool) {
    let font = FontId::new(h.size, semibold());
    let under = decor::reserve(ui);
    let mut text =
        LayoutJob::single_section(h.title.into(), TextFormat::simple(font.clone(), h.color));
    let mut says = h.title.to_string();
    let mut apart = decor::past_title(ui);
    for (words, color) in &h.holds {
        says = format!("{says}, {words}");
        if h.folded {
            let small = TextStyle::Small.resolve(ui.style());
            text.append(words, apart, TextFormat::simple(small, *color));
            apart = 10.0;
        }
    }
    if let Some(place) = h.place {
        says = format!("{says}, {place}");
    }
    let mark = IdSalt::new("open or folded");
    let row = ui.scope(|ui| {
        ui.spacing_mut().button_padding = PAD;
        let width = ui.available_width();
        Button::new((Atom::custom(mark, Vec2::splat(MARK)), text, Atom::grow()))
            .frame_when_inactive(false)
            .min_size(vec2(width, TALL))
            .wrap()
            .atom_ui(ui)
    });
    said::heading(ui, &row.response, h.title, 2);
    let at = row.inner.rect(mark);
    let r = said::named(row.inner.response, &says);
    focus::note(ui, r.id, r.rect);
    said::expanded(&r, !h.folded);
    if let Some(at) = at {
        let line = ui.fonts_mut(|f| f.row_height(&font));
        compact::mark(ui, at, r.rect, !h.folded, line);
        let words = widgets::text_width(ui, RichText::new(h.title).font(font));
        let from = at.right() + ui.spacing().icon_spacing;
        let line = r.rect.shrink2(PAD);
        let on = Rect::from_min_max(
            pos2(from, line.top()),
            pos2((from + words).min(line.right()), line.bottom()),
        );
        decor::fold_heading(ui, under, at, on, h.folded);
    }
    let asked = said::expansion(ui.ctx(), r.id).map(|open| open == h.folded);
    let pressed = asked.unwrap_or_else(|| r.clicked());
    (r, pressed)
}
