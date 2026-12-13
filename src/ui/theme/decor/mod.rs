//! What the showy looks draw besides their colours, through a few hooks
//! named for where they draw: each part's backdrop (`part`), round a
//! filled button, the shown project's row, a section heading and a sheet's
//! title, round the control the keyboard is on (`finish`), and on a
//! theme's card in Settings. The edge under the session bar is the bar's
//! own backdrop, drawn in room its look keeps along the bar's foot
//! (`Form::bar_room`). A look that draws nothing somewhere leaves that
//! hook empty; the calm looks leave them all.
//!
//! Drawing is the same every frame: nothing moves, nothing is random (a
//! wobble or a speck comes from a fixed hash of what it is of) and nothing
//! is made per frame that could be kept (`cache`). It never goes over
//! text: a backdrop or a glow lies under the content, in a place kept for
//! it before the content was drawn, and an outline or a ring goes round
//! what it marks. Each look names the strongest colour its drawing puts
//! behind or beside text (`strongest`), and the contrast test holds every
//! text colour to it.

mod anime;
mod bevel;
mod blueprint;
mod brush;
mod bubbles;
pub mod cache;
mod cartoon;
mod chalk;
mod denim;
mod doodles;
pub(crate) use doodles::Boards;
mod hooks;
mod legal;
mod nature;
mod neon;
mod phosphor;
pub mod pixels;
mod scallops;
mod whiteboard;

use super::{Look, Palette, look, visuals};
use egui::layers::ShapeIdx;
use egui::{Color32, Context, Id, LayerId, Margin, Painter, Rect, Shape, Ui, pos2};

pub use anime::TITLE_ROOM as ANIME_TITLE;
pub use blueprint::BAR_ROOM as BLUEPRINT_BAR;
pub use cartoon::BAR_ROOM as CARTOON_BAR;
pub use cartoon::TITLE_ROOM as CARTOON_TITLE;
pub use chalk::{BAR_ROOM as CHALK_BAR, LEDGE};
pub use denim::BAR_ROOM as DENIM_BAR;
pub use denim::TITLE_ROOM as DENIM_TITLE;
pub use legal::BAR_ROOM as LEGAL_BAR;
pub use nature::BAR_ROOM as NATURE_BAR;
pub use neon::BAR_ROOM as NEON_BAR;

use hooks::{Around, put};
pub use hooks::{card, heading, reserve, shown_row, title, under_button};

/// How far an outline round the project list's shown row reaches past it,
/// in points, and the most of a glow round it that shows.
pub const ROW_ROOM: i8 = 5;

/// The parts of the window that have a backdrop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// The session bar along the top.
    Bar,
    /// The activity strip along the bottom.
    Strip,
    /// The project list.
    List,
    /// The project view's card in the middle of the window.
    Main,
    /// A sheet over the window.
    Sheet,
}

impl Look {
    /// Whether it draws anything besides its colours.
    pub fn draws(self) -> bool {
        !matches!(self, Look::Dark | Look::Light | Look::HighContrast)
    }
}

/// A place kept under a part's content, on its layer and within its
/// clip, that a drawing is put in once the frame knows what goes there.
#[derive(Clone, Copy, Debug)]
struct Slot {
    layer: LayerId,
    clip: Rect,
    at: ShapeIdx,
}

/// This frame's places: one per part drawn for the glow round the control
/// with the keyboard, innermost last; the menus open, on their layers;
/// the session bar's foot, which is drawn once the project list beside it
/// is laid out; and where the list is.
#[derive(Clone, Default)]
struct Frame {
    glows: Vec<Slot>,
    menus: Vec<(LayerId, Rect)>,
    foot: Option<(Slot, Rect)>,
    list: Option<Rect>,
    boards: [Option<Slot>; 2],
    sheet: bool,
}

fn frame_id() -> Id {
    Id::unique("decor frame")
}

fn this_frame<R>(ctx: &Context, f: impl FnOnce(&mut Frame) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default::<Frame>(frame_id())))
}

/// Where a sheet's title is, for the sheet's backdrop to draw round.
fn title_id(layer: LayerId) -> Id {
    Id::unique("decor title").with(layer)
}

/// Runs `add`, the content of `part`, which a frame with `margin` holds.
/// Its look's drawing for the part goes over the part's fill and under
/// its content, clipped to it, once its size is known.
pub fn part<R>(ui: &mut Ui, part: Part, margin: Margin, add: impl FnOnce(&mut Ui) -> R) -> R {
    let look = look(ui.ctx());
    if !look.draws() {
        return add(ui);
    }
    let backdrop = ui.painter().add(Shape::Noop);
    let drawing = (matches!(look, Look::Chalkboard | Look::Whiteboard | Look::Bubbles)
        && matches!(part, Part::List | Part::Main))
    .then(|| ui.painter().add(Shape::Noop));
    let glow = ui.painter().add(Shape::Noop);
    let r = add(ui);
    // A sheet is only as tall as what it holds; a panel fills its room.
    let inner = match part {
        Part::Sheet => ui.min_rect(),
        _ => ui.max_rect(),
    };
    let rect = inner + margin;
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let slot = |at| Slot {
        layer: painter.layer_id(),
        clip: painter.clip_rect(),
        at,
    };
    let ctx = ui.ctx().clone();
    this_frame(&ctx, |f| {
        f.glows.push(slot(glow));
        f.sheet |= part == Part::Sheet;
        if let Some(at) = drawing {
            f.boards[usize::from(part == Part::Main)] = Some(slot(at));
        }
        match part {
            Part::List => f.list = Some(rect),
            Part::Bar if look == Look::Cartoon => f.foot = Some((slot(backdrop), rect)),
            _ => {}
        }
    });
    let title = ctx.data_mut(|d| {
        let id = title_id(painter.layer_id());
        let title = d.get_temp::<Rect>(id);
        d.remove::<Rect>(id);
        title
    });
    let p = Palette::look(look);
    let shapes = match look {
        Look::Dark | Look::Light | Look::HighContrast => Vec::new(),
        Look::FutureNeon => neon::part(part, rect, &painter, ui.cursor().top()),
        Look::LegalPad => legal::part(part, rect, &painter, p),
        Look::Blueprint => blueprint::part(part, rect, &painter),
        Look::GreenScreen => phosphor::part(part, rect, &painter, p),
        Look::Chalkboard => chalk::part(part, rect, &painter),
        Look::Cartoon => cartoon::part(part, rect, &painter, p, title),
        Look::Whiteboard => whiteboard::part(part, rect, &painter),
        Look::Anime => anime::part(part, rect, &painter, p, title),
        Look::Denim => denim::part(part, rect, &painter, p, title),
        Look::Nature => nature::part(part, rect, &painter, p, title),
        Look::Bubbles => bubbles::part(part, rect, &painter, ui.cursor().top()),
    };
    painter.set(backdrop, Shape::Vec(shapes));
    r
}

/// Notes a menu open this frame at `rect` on `layer`, for `finish` to ring
/// the item the keyboard is on. A menu keeps no place under its items, so
/// it has a ring but no glow.
pub fn menu(ctx: &Context, layer: LayerId, rect: Rect) {
    if look(ctx).draws() {
        this_frame(ctx, |f| f.menus.push((layer, rect)));
    }
}

/// Once a frame, after everything else: the session bar's foot, beside
/// the list as it is laid out this frame, and round the control the
/// keyboard is on, a glow in the place kept under the part it is in and a
/// ring on top, outside it.
pub fn finish(ctx: &Context) {
    let frame = this_frame(ctx, std::mem::take);
    let look = look(ctx);
    if !look.draws() {
        return;
    }
    let p = Palette::look(look);
    if let Some((slot, bar)) = frame.foot {
        let painter = Painter::new(ctx.clone(), slot.layer, slot.clip);
        let foot = cartoon::foot(ctx, bar, frame.list, p);
        painter.set(slot.at, Shape::Vec(foot));
    }
    let Some(id) = ctx.memory(|m| m.focused()) else {
        return;
    };
    let Some(w) = ctx.viewport(|v| v.this_pass.widgets.get(id).copied()) else {
        return;
    };
    let inside = |s: &&Slot| s.layer == w.layer_id && s.clip.intersects(w.rect);
    let seen = seen(w.rect, w.interact_rect);
    let around = around(ctx, look, w.rect);
    if let Some(slot) = frame.glows.iter().rev().find(inside) {
        let painter = Painter::new(ctx.clone(), slot.layer, seen.intersect(slot.clip));
        put(&painter, slot.at, around);
    } else if let Some((layer, rect)) = frame.menus.iter().find(|m| m.0 == w.layer_id)
        && !around.1.is_empty()
    {
        let painter = Painter::new(ctx.clone(), *layer, seen.intersect(*rect));
        painter.add(Shape::Vec(around.1));
    }
}

/// What `look` draws round the control the keyboard is on at `rect`: a
/// glow under it and a ring on top.
fn around(ctx: &Context, look: Look, rect: Rect) -> Around {
    let p = Palette::look(look);
    let radius = visuals::form(look).radius;
    match look {
        Look::FutureNeon => (neon::focus(rect, radius), Vec::new()),
        Look::GreenScreen => (phosphor::focus(rect, radius, p), Vec::new()),
        Look::Cartoon => (Vec::new(), cartoon::focus(ctx, rect, radius, p)),
        _ => Around::default(),
    }
}

/// How far a ring or glow round the focused control reaches outside it.
const AROUND: f32 = 24.0;

/// Where a ring round a control at `rect`, of which `seen` is in sight, may
/// show: round the sides in sight, and not past a side its scroll area
/// cuts off.
fn seen(rect: Rect, seen: Rect) -> Rect {
    let reach = |cut: bool| if cut { 0.0 } else { AROUND };
    Rect::from_min_max(
        pos2(
            seen.left() - reach(seen.left() > rect.left()),
            seen.top() - reach(seen.top() > rect.top()),
        ),
        pos2(
            seen.right() + reach(seen.right() < rect.right()),
            seen.bottom() + reach(seen.bottom() < rect.bottom()),
        ),
    )
}

/// The strongest colours `look`'s drawing puts behind or beside text and
/// controls, after blending, each named for where: every text colour must
/// hold 4.5:1 against each of them, and outlines, rings and edges 3:1.
pub fn strongest(look: Look) -> Vec<(&'static str, Color32)> {
    strongest_on(look, Palette::look(look))
}

/// `strongest` over the fills of `p`, which the palette of `look` asks
/// for while it is made: nothing here reads the palette `look` keeps.
pub fn strongest_on(look: Look, p: &Palette) -> Vec<(&'static str, Color32)> {
    match look {
        Look::Dark | Look::Light | Look::HighContrast => Vec::new(),
        Look::FutureNeon => neon::strongest(p),
        Look::LegalPad => legal::strongest(p),
        Look::Blueprint => blueprint::strongest(p),
        Look::GreenScreen => phosphor::strongest(p),
        Look::Chalkboard => chalk::strongest(p),
        Look::Cartoon => cartoon::strongest(),
        Look::Whiteboard => whiteboard::strongest(),
        Look::Anime => anime::strongest(p),
        Look::Denim => denim::strongest(p),
        Look::Nature => nature::strongest(p),
        Look::Bubbles => bubbles::strongest(),
    }
}

#[cfg(test)]
#[path = "focus_tests.rs"]
mod focus_tests;
#[cfg(test)]
#[path = "grid_tests.rs"]
mod grid_tests;
#[cfg(test)]
#[path = "showy_tests.rs"]
mod showy_tests;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
