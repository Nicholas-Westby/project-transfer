//! The player of a tour: what the guide says, as it is said, and what
//! starts, steps through and ends it.

use super::icons::{self, Icon};
use super::options::Options;
use super::session::Session;
use super::stage::{self, Stage};
use super::{captions, claims, guide, light};
use crate::ui::{
    dialogs, held, rows, said, scroll, sheets, theme, theme::Palette, tips::Tips as _, widgets,
};
use egui::{
    Align2, Atom, Button, Color32, Id, IdSalt, Label, Margin, Modal, Painter, Response, RichText,
    ScrollArea, Shape, Stroke, Ui, Vec2, pos2, vec2,
};

/// Round what is in the player, and in the smaller one.
const PAD: Margin = Margin::symmetric(16, 12);
const SMALL_PAD: Margin = Margin::symmetric(12, 8);
/// A player narrower than this shows marks alone on its smaller buttons.
const ROOM_FOR_WORDS: f32 = 580.0;

pub(super) enum Action {
    None,
    Restart,
    Close,
}

pub(super) fn show(ui: &Ui, id: Id, s: &mut Session, opts: &mut Options, failed: bool) -> Action {
    let ctx = ui.ctx();
    let screen = ctx.content_rect();
    let stage = s.stage(ctx);
    let pad = if stage::small(screen) { SMALL_PAD } else { PAD };
    let frame = dialogs::sheet_frame(ui).inner_margin(pad);
    let (fill, edge) = (frame.fill, frame.stroke);
    let around = frame.total_margin().sum();
    let tallest = stage::tallest(screen);
    let area = Modal::default_area(id)
        .anchor(Align2::LEFT_TOP, stage.player.min - screen.min)
        .default_size(vec2(stage.player.width(), tallest));
    let layer = area.layer();
    sheets::enter(ctx, id, layer);
    let p = ctx.layer_painter(layer);
    let pose = stage
        .guide
        .map(|(feet, tall)| s.pose(feet, tall, opts.quiet));
    p.rect_filled(stage.strip, 0, Palette::of(ctx).ground);
    light::shine(&p, stage, s.lit.filter(|_| s.started), pose.as_ref());
    if let Some(pose) = &pose {
        guide::guide(&p, pose);
    }
    let response = Modal::new(id)
        .area(area)
        .frame(frame)
        // The light dims the window instead.
        .backdrop_color(Color32::TRANSPARENT)
        .show(ctx, |ui| {
            sheets::node(ui);
            ui.set_width(stage.player.width() - around.x);
            if pose.is_some() {
                tail(&p, stage, fill, edge);
            }
            let tallest = tallest - around.y;
            let area = ScrollArea::vertical()
                .max_height(tallest)
                // An area only has the height it had the pass before: this
                // gives a taller step its room at once.
                .min_scrolled_height(tallest)
                .auto_shrink([false, true]);
            let face = pose.is_none();
            scroll::show(ui, area, |ui| match s.started {
                true => playback(ui, s, opts, face, failed && !opts.muted),
                false => preview(ui, s, opts, face),
            })
            .inner
        });
    sheets::leave(ctx, id, layer);
    let tall = response.response.rect.height();
    if (tall - s.tall).abs() > 0.5 && tall > 60. {
        s.tall = tall;
        rows::again(ctx, "a tour's player changed its height");
    }
    // Keep intercepting clicks over the highlighted control, even double
    // clicks. Only End tour or Escape should uncover the live window.
    if !response.backdrop_response.clicked() && response.should_close() {
        Action::Close
    } else {
        response.inner
    }
}

/// Makes the player a balloon of the guide's words.
fn tail(p: &Painter, stage: Stage, fill: Color32, edge: Stroke) {
    let at = stage.player;
    let (x, y) = (at.left() + edge.width, at.top() + 0.42 * at.height());
    let corners = [
        pos2(x, y - 9.),
        pos2(at.left() - 9., y + 3.),
        pos2(x, y + 9.),
    ];
    p.add(Shape::convex_polygon(corners.to_vec(), fill, Stroke::NONE));
    p.add(Shape::line(corners.to_vec(), edge));
}

/// The first line: `title`, `more` about it beside it, and `end` at the
/// right. The guide's `face` leads it where the guide has no room.
fn heading<R>(
    ui: &mut Ui,
    face: bool,
    title: &str,
    more: &str,
    end: impl FnOnce(&mut Ui) -> R,
) -> R {
    let row = rows::Ends::new(ui, "tour title").truncate();
    let left = |ui: &mut Ui| {
        if face {
            let (rect, _) = ui.allocate_exact_size(vec2(20., 20.), egui::Sense::hover());
            guide::face(ui.painter(), rect.center() + vec2(0., 2.), 20.);
        }
        let r = widgets::section(ui, title);
        sheets::named_by(ui.ctx(), r.id);
        ui.add_space(4.);
        widgets::muted(ui, more);
    };
    row.show(ui, left, end).1
}

fn preview(ui: &mut Ui, s: &mut Session, opts: &mut Options, face: bool) -> Action {
    let seconds: f32 = s.steps.iter().map(|(_, step)| step.clip.duration()).sum();
    let title = format!("{} tour", s.topic.unwrap().name());
    let steps = widgets::plural(s.steps.len() as u64, "step", "steps");
    let more = format!("{steps}  ·  {:.0} seconds", seconds / opts.speed());
    heading(ui, face, &title, &more, |_| {});
    ui.add_space(2.);
    ui.add(Label::new(claims::START.text).wrap());
    ui.add_space(8.);
    controls(ui, opts, |ui, _| {
        let mut action = Action::None;
        if primary(ui, Icon::Play, "Start tour").clicked() {
            s.started = true;
            s.focus_pause = true;
            s.paused = false;
        }
        if ui.button("Cancel").clicked() {
            action = Action::Close;
        }
        action
    })
}

pub(super) fn playback(
    ui: &mut Ui,
    s: &mut Session,
    opts: &mut Options,
    face: bool,
    silent: bool,
) -> Action {
    let (n, all) = (s.index + 1, s.steps.len());
    let mut more = format!("{n} of {all}");
    if !stage::small(ui.ctx().content_rect()) {
        more = format!(
            "{}  ·  {more}",
            s.topic.map_or("Highlights", super::Topic::name)
        );
    }
    let label = if s.topic.is_some() {
        "End tour"
    } else {
        "End video"
    };
    let end = |ui: &mut Ui| widgets::quiet(ui, label, None).clicked();
    let ended = heading(ui, face, s.current().title, &more, end);
    captions::show(ui, s);
    if silent {
        widgets::small_muted(ui, "Audio unavailable. Follow the captions.");
    }
    captions::progress(ui, s);
    ui.add_space(4.);
    let action = controls(ui, opts, |ui, words| {
        if button(ui, s, n > 1, (Icon::Back, "Previous"), words) {
            s.select(s.index - 1);
            // The first step has no Previous for the keyboard to stay on.
            s.focus_pause = s.index == 0;
        }
        let last = n == all;
        let (icon, label) = match (s.finished(), last, s.paused) {
            (true, true, _) if s.topic.is_none() => (Icon::Again, "Restart video"),
            (true, true, _) => (Icon::Again, "Restart tour"),
            (true, false, _) => (Icon::Play, "Play next"),
            (_, _, true) => (Icon::Play, "Resume"),
            _ => (Icon::Pause, "Pause"),
        };
        let play = primary(ui, icon, label);
        if std::mem::take(&mut s.focus_pause) {
            play.request_focus();
        }
        if play.clicked() {
            if s.finished() {
                s.select(if last { 0 } else { n });
            }
            s.paused = !s.paused;
        }
        if button(ui, s, !last, (Icon::Next, "Next"), words) {
            s.select(n);
            s.focus_pause = n + 1 == all;
        }
        if button(ui, s, true, (Icon::Again, "Replay step"), words) {
            s.select(s.index);
            s.paused = false;
            return Action::Restart;
        }
        Action::None
    });
    if ended { Action::Close } else { action }
}

/// The player's row of buttons, the options at its end.
pub(super) fn controls<R>(
    ui: &mut Ui,
    opts: &mut Options,
    add: impl FnOnce(&mut Ui, bool) -> R,
) -> R {
    let words = ui.available_width() >= ROOM_FOR_WORDS;
    ui.scope(|ui| {
        if !words {
            ui.spacing_mut().button_padding.x = 8.;
            ui.spacing_mut().item_spacing.x = 6.;
        }
        let row = rows::Ends::new(ui, "tour player").height(30.).least(190.);
        row.show(ui, |ui| add(ui, words), |ui| opts.show(ui)).0
    })
    .inner
}

/// Whether a button with a mark, and its words beside it where there is
/// room, was pressed.
fn button(ui: &mut Ui, s: &mut Session, on: bool, (icon, text): (Icon, &str), words: bool) -> bool {
    let mark = Atom::custom(IdSalt::new("mark"), Vec2::splat(icons::SIZE));
    let button = match words {
        true => Button::new((mark, text)),
        false => Button::new(mark).min_size(vec2(28., 0.)),
    };
    let r = held::button(ui, on, button);
    let ink = Palette::of(ui.ctx()).ink;
    let faded = ink.gamma_multiply(ui.visuals().disabled_alpha());
    let at = match words {
        true => r.rect.left_center() + vec2(ui.spacing().button_padding.x + icons::SIZE / 2., 0.),
        false => r.rect.center(),
    };
    icon.paint(ui.painter(), at, if on { ink } else { faded });
    if words {
        return r.clicked();
    }
    let r = said::named(r, text);
    let pressed = r.clicked();
    // The name lies over the words of the step. As with a pointer, it goes
    // once the button is pressed, until the keyboard comes to it again.
    if s.pressed == Some(r.id) && !r.has_focus() {
        s.pressed = None;
    }
    if pressed {
        s.pressed = Some(r.id);
    }
    if s.pressed != Some(r.id) || r.hovered() {
        r.tip(text);
    }
    pressed
}

/// The main one. It keeps its place and its width as its words change.
fn primary(ui: &mut Ui, icon: Icon, text: &str) -> Response {
    let paint = Palette::of(ui.ctx()).primary;
    let id = IdSalt::new("mark");
    let mark = Atom::custom(id, Vec2::splat(icons::SIZE));
    let text = RichText::new(text)
        .color(paint.text)
        .font(theme::action_font());
    let button = Button::new((mark, text)).min_size(vec2(96., 0.));
    widgets::glowing(ui, paint, |ui| {
        let laid = button.atom_ui(ui);
        if let Some(at) = laid.rect(id) {
            icon.paint(ui.painter(), at.center(), paint.text);
        }
        laid.response
    })
}
