//! Pictures in the window: how large one shows, what it is drawn from, what
//! stands in for a file that has none, and what a screen reader hears.

pub mod actual;
mod difference;
mod laid;
mod slider;
mod stops;
pub mod two;
pub mod words;

use super::theme::{self, Palette};
use crate::pictures::{Copies, Picture};
use egui::emath::GuiRounding as _;
use egui::epaint::RectShape;
use egui::{
    Align2, Color32, ColorImage, FontId, Id, Label, Painter, Rect, RichText, Role, Sense, Stroke,
    StrokeKind, TextureFilter, TextureOptions, TextureWrapMode, Ui, UiBuilder, Vec2, WidgetInfo,
    pos2, vec2,
};
use std::sync::Arc;

/// How long the longest side of a tiny picture is at most, such as an
/// icon's, which shows larger than it is.
const TINY: f32 = 128.0;
/// The room between a picture and the edge of what it stands in.
pub const MARGIN: f32 = 8.0;
/// The least height of what a picture stands in.
const LEAST: f32 = 96.0;
/// A square of the pattern behind a picture that can be seen through.
const SQUARE: f32 = 8.0;
const ALL: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

/// How large a picture shows in `room` that has `own` pixels: all of it, a
/// point for each pixel at most. A tiny one shows larger, each pixel as wide
/// as its neighbour.
pub fn fit(own: Vec2, room: Vec2) -> Vec2 {
    let own = own.max(Vec2::splat(1.0));
    let larger = (TINY / own.max_elem()).floor().max(1.0);
    let scale = (room.x / own.x).min(room.y / own.y).min(larger);
    let scale = if scale > 1.0 { scale.floor() } else { scale };
    // Of a line of pixels, as long as it may be, something shows.
    (own * scale).max(Vec2::splat(1.0))
}

pub fn own(picture: &Picture) -> Vec2 {
    let [wide, high] = picture.sides();
    vec2(wide as f32, high as f32)
}

/// How large what there is of a picture to draw is beside the picture that
/// its file has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kept {
    /// Each way: a narrow one of whole pixels isn't quite as narrow as it is
    /// short.
    pub each: Vec2,
    /// By its longer side, as it is said.
    pub part: f32,
}

/// How much is kept of `picture`: all of it unless that is too large, or for
/// this computer's graphics card, or another computer sent a smaller copy.
pub fn kept(ui: &Ui, picture: &Picture) -> Kept {
    let most = ui.input(|i| i.max_texture_side);
    let largest = picture.pixels.for_side(f32::INFINITY, most);
    let [wide, high] = largest.resolution();
    let own = own(picture);
    let each = (vec2(wide as f32, high as f32) / own).min(Vec2::splat(1.0));
    let part = if own.x > own.y { each.x } else { each.y };
    Kept { each, part }
}

/// The same for `two` that are held against each other. A smaller copy from
/// another computer is made larger beside one of which there is more.
pub fn kept_of_two(ui: &Ui, two: [&Picture; 2]) -> Kept {
    let [a, b] = two.map(|p| kept(ui, p));
    match two.map(Picture::is_still) {
        [false, true] => a,
        [true, false] => b,
        _ if b.part < a.part => b,
        _ => a,
    }
}

/// Draws all of `pixels` in `rect`.
pub fn paint(p: &Painter, pixels: &Copies, rect: Rect, radius: u8) {
    let ctx = p.ctx();
    let long = rect.size().max_elem() * ctx.pixels_per_point();
    let most = ctx.input(|i| i.max_texture_side);
    let image = pixels.for_side(long, most);
    // Shown larger than it is, a pixel is a square and no blur.
    let options = match long >= 2.0 * image.width().max(image.height()) as f32 {
        true => TextureOptions::NEAREST,
        false => TextureOptions::LINEAR,
    };
    let id = Id::unique(("a picture's pixels", Arc::as_ptr(image) as usize, options));
    let texture = ctx.load_texture_cached("picture", id, Arc::clone(image), options);
    let shape = RectShape::filled(rect, radius, Color32::WHITE);
    p.add(shape.with_texture(texture.id(), ALL));
}

/// What shows through a picture: squares of two greys, neither so light nor
/// so dark that what is drawn in black or in white is lost on it.
fn checks(p: &Painter, rect: Rect, radius: u8) {
    let greys = match Palette::of(p.ctx()).dark {
        true => [0x5e, 0x6c],
        false => [0xb8, 0xca],
    };
    let [a, b] = greys.map(Color32::from_gray);
    let image = ColorImage::new([2, 2], vec![a, b, b, a]);
    let options = TextureOptions {
        magnification: TextureFilter::Nearest,
        minification: TextureFilter::Nearest,
        wrap_mode: TextureWrapMode::Repeat,
        mipmap_mode: None,
    };
    let id = Id::unique("what shows through a picture");
    let texture = p.ctx().load_texture_cached("squares", id, image, options);
    let part = Rect::from_min_size(pos2(0.0, 0.0), rect.size() / (2.0 * SQUARE));
    let shape = RectShape::filled(rect, radius, Color32::WHITE);
    p.add(shape.with_texture(texture.id(), part));
}

/// Draws `picture` in `rect`, over squares where it can be seen through, and
/// with a line round it: one as light as what it stands in has no edge
/// otherwise.
pub fn draw(p: &Painter, picture: &Picture, rect: Rect, radius: u8) {
    if picture.see_through {
        checks(p, rect, radius);
    }
    paint(p, &picture.pixels, rect, radius);
    let line = Stroke::new(1.0, Palette::of(p.ctx()).border());
    p.rect_stroke(rect, radius, line, StrokeKind::Outside);
}

/// What a picture stands in.
pub fn well(ui: &Ui, rect: Rect) {
    let radius = theme::form(ui.ctx()).radius;
    let field = Palette::of(ui.ctx()).field;
    ui.painter().rect_filled(rect, radius, field);
}

/// How tall that is for a picture with `own` pixels in `room`.
pub fn tall(own: Vec2, room: Vec2) -> f32 {
    let inside = fit(own, room - Vec2::splat(2.0 * MARGIN));
    (inside.y.ceil() + 2.0 * MARGIN).max(LEAST).min(room.y)
}

/// Where a picture with `own` pixels is in the middle of `well`, on whole
/// pixels: between two, all of it would be a little blurred.
pub fn placed(ui: &Ui, own: Vec2, well: Rect) -> Rect {
    let size = fit(own, well.shrink(MARGIN).size());
    let at = well.center() - size / 2.0;
    Rect::from_min_size(at.round_to_pixels(ui.pixels_per_point()), size)
}

/// Draws `picture` in the middle of `well`. A screen reader calls it `name`,
/// and says what it is.
pub fn stand(ui: &Ui, picture: &Picture, name: &str, well: Rect) {
    self::well(ui, well);
    shown(ui, picture, name, placed(ui, own(picture), well));
}

/// Draws `picture` as small as goes in `rect`, for a card that says beside
/// it what it is.
pub fn small(ui: &Ui, picture: &Picture, rect: Rect) {
    let size = fit(own(picture), rect.size() - Vec2::splat(4.0));
    let at = rect.center() - size / 2.0;
    let at = Rect::from_min_size(at.round_to_pixels(ui.pixels_per_point()), size);
    draw(ui.painter(), picture, at, 0);
    if let Some(moment) = words::moment(picture) {
        stands_still(ui, at, moment);
    }
}

/// Draws `picture` in `at`, which a screen reader calls `name`.
fn shown(ui: &Ui, picture: &Picture, name: &str, at: Rect) {
    draw(ui.painter(), picture, at, 0);
    if let Some(moment) = words::moment(picture) {
        stands_still(ui, at, moment);
    }
    named(ui, at, name, &format!("{name}, {}", words::is(picture)));
}

/// `at` is a picture that a screen reader calls `said`. `salt` tells it from
/// others.
fn named(ui: &Ui, at: Rect, salt: &str, said: &str) {
    let id = ui.scope_id().with(("a picture", salt));
    let r = ui.interact(at, id, Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Image, true, said));
}

/// One picture, called `name`, in at most `room` points of height.
pub fn one(ui: &mut Ui, picture: &Picture, name: &str, room: f32) {
    let room = vec2(ui.available_width(), room.max(LEAST));
    let size = vec2(room.x, tall(own(picture), room));
    let (well, _) = ui.allocate_exact_size(size, Sense::hover());
    stand(ui, picture, name, well);
}

/// How tall `picture` is in the viewer with what it stands in, in at most
/// `room` points.
pub fn height(ui: &Ui, picture: &Picture, room: f32) -> f32 {
    let room = vec2(ui.available_width(), room.max(LEAST));
    match actual::counts(ui, own(picture), room) {
        true => actual::tall(ui, own(picture) * kept(ui, picture).each, room),
        false => tall(own(picture), room),
    }
}

/// One picture, called `name`, in at most `room` points of the opening
/// `opened` of the viewer.
pub fn viewed(ui: &mut Ui, picture: &Picture, name: &str, room: f32, opened: u64) {
    let size = vec2(ui.available_width(), height(ui, picture, room));
    let (well, _) = ui.allocate_exact_size(size, Sense::hover());
    in_viewer(ui, picture, name, well, opened);
}

/// Draws the one `picture` that shows in the viewer in `well`.
fn in_viewer(ui: &mut Ui, picture: &Picture, name: &str, well: Rect, opened: u64) {
    if !actual::counts(ui, own(picture), well.size()) {
        return stand(ui, picture, name, well);
    }
    let seen = actual::Seen {
        opened,
        own: own(picture) * kept(ui, picture).each,
        first: Vec2::ZERO,
        drags: true,
    };
    actual::one(ui, &seen, name, well, |ui, at| shown(ui, picture, name, at));
}

/// `why` in place of a picture, `tall` points of it.
pub fn none(ui: &mut Ui, why: &str, tall: f32) {
    let size = vec2(ui.available_width(), tall.max(LEAST));
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    well(ui, rect);
    let inside = rect.shrink2(vec2(16.0, MARGIN));
    let muted = Palette::of(ui.ctx()).muted();
    let text = || Label::new(RichText::new(why).color(muted)).wrap();
    // It is measured first, to stand in the middle.
    let layout = egui::Layout::top_down(egui::Align::Center);
    let ghost = UiBuilder::new()
        .max_rect(inside)
        .layout(layout)
        .sizing_pass()
        .invisible();
    let high = ui
        .new_child(ghost)
        .add(text().selectable(false))
        .rect
        .height();
    let top = (inside.center().y - high / 2.0).max(inside.top());
    let at = inside.with_min_y(top);
    ui.scope_builder(UiBuilder::new().max_rect(at).layout(layout), |ui| {
        ui.add(text())
    });
}

/// Says over a `moment` of what moves that it is one: the mark on a video
/// that is ready to play, and the words that this one isn't, where there is
/// room for them.
fn stands_still(ui: &Ui, at: Rect, moment: &str) {
    let font = FontId::proportional(12.0);
    let ink = Color32::WHITE;
    let words = ui.painter().layout_no_wrap(moment.into(), font, ink);
    let (pad, mark) = (6.0, 9.0);
    let high = words.size().y + pad;
    let long = pad + mark + 5.0 + words.size().x + pad;
    let has_words = at.width() > long + 2.0 * pad && at.height() > 3.0 * high;
    let wide = if has_words { long } else { high };
    if at.width() < wide || at.height() < high {
        return;
    }
    let away = if has_words { pad } else { 0.0 };
    let min = at.left_bottom() + vec2(away, -away - high);
    let badge = Rect::from_min_size(min, vec2(wide, high));
    // Dark enough for white over whatever the video shows there.
    ui.painter()
        .rect_filled(badge, 4.0, Color32::from_black_alpha(178));
    let start = match has_words {
        true => badge.left() + pad,
        false => badge.center().x - mark / 2.0 + 1.0,
    };
    let play = Rect::from_center_size(
        pos2(start + mark / 2.0, badge.center().y),
        Vec2::splat(mark),
    );
    play_mark(ui.painter(), play, ink);
    if has_words {
        let from = pos2(play.right() + 5.0, badge.center().y);
        let at = Align2::LEFT_CENTER.anchor_size(from, words.size());
        ui.painter().galley(at.min, words, ink);
    }
}

/// The mark of what plays, in `rect`.
pub fn play_mark(p: &Painter, rect: Rect, ink: Color32) {
    let points = vec![rect.left_top(), rect.right_center(), rect.left_bottom()];
    p.add(egui::Shape::convex_polygon(points, ink, Stroke::NONE));
}

#[cfg(test)]
#[path = "pictures/tests.rs"]
mod tests;
