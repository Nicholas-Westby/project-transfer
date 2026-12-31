//! Narrated tours of the window and of its sheets. A tour reads where
//! controls are from what is drawn, never actions or access to the
//! backend, and its player takes all input while it is open, over the
//! control it points at too.

mod button;
mod captions;
mod claims;
mod controls;
mod guide;
mod icons;
mod light;
mod list;
mod options;
mod pen;
mod script;
mod session;
mod stage;

use super::{dialogs, sheets};
use crate::narration::Player;
pub(super) use button::{heading, heading_in_row, offer, offer_beside, setting};
pub(super) use claims::{Target, Topic};
use egui::{Align, Context, Id, Rect, Response, Ui, style::ScrollAnimation};
pub(super) use list::list;
use session::Session;
use std::time::Duration;

/// What a frame tells its tour, and the tour the frame.
#[derive(Clone, Copy, Default)]
struct Frame {
    /// Its user has the tours hidden, so nothing offers one.
    hidden: bool,
    /// The tour whose button was pressed.
    asked: Option<Topic>,
    /// The controls drawn so far, a bit each: a tour leaves out the rest.
    seen: u64,
    /// The control the tour points at, and where it turned up.
    wanted: Option<Target>,
    spot: Option<Rect>,
    /// The part of the window the player leaves free, and whether what is
    /// scrolled into it moves there at once.
    view: Option<Rect>,
    at_once: bool,
    /// Where a sheet ends while a tour of it is open.
    floor: Option<f32>,
    /// The top of the control the tour points at, or of the area that
    /// scrolls to it, and how much of its sheet was over that last frame.
    first: Option<f32>,
    head: f32,
}

fn frame(ctx: &Context) -> Frame {
    ctx.data(|d| d.get_temp(Id::unique("tour")).unwrap_or_default())
}

fn store(ui: &Ui, frame: Frame) {
    ui.data_mut(|d| d.insert_temp(Id::unique("tour"), frame));
}

/// The foot of the room a sheet has: the window's, or the top of the
/// player while a tour of the sheet is open.
pub(super) fn floor(ctx: &Context) -> f32 {
    let bottom = ctx.content_rect().bottom();
    frame(ctx).floor.unwrap_or(bottom)
}

/// Whether a tour of a sheet is open. The sheet scrolls apart then, to what
/// the tour points at, and is where it was once that is over.
pub(super) fn of_a_sheet(ctx: &Context) -> bool {
    frame(ctx).floor.is_some()
}

/// Whether a sheet gives the space over it and its own buttons to its body,
/// which a low window with the player in it leaves little room. Nobody can
/// press the buttons then, so only the steps that point at one need them.
pub(super) fn lends_room(ctx: &Context) -> bool {
    use Target::{Go, Save};
    let f = frame(ctx);
    let elsewhere = !matches!(f.wanted, None | Some(Go | Save));
    f.floor.is_some() && elsewhere && ctx.content_rect().height() < 500.
}

/// How much of a sheet is over what its tour points at, or over the area
/// that scrolls to it: its title and mostly its tabs.
pub(super) fn head(ctx: &Context) -> f32 {
    frame(ctx).head
}

/// Says that the top of the sheet just drawn is at `top`.
pub(super) fn sheet_at(ui: &Ui, top: f32) {
    let mut f = frame(ui);
    if let Some(first) = f.first.take() {
        f.head = first - top;
        store(ui, f);
    }
}

/// Says where the control `target` of a tour is. Of several, such as the
/// rows of a list, the first counts.
pub(super) fn mark(ui: &Ui, target: Target, r: &Response) {
    mark_at(ui, target, r.rect);
}

/// `mark` for what is more than one control. It is read each pass, so the
/// light follows a window that is resized or scrolled. An unseen pass that
/// only measures counts for nothing.
pub(super) fn mark_at(ui: &Ui, target: Target, rect: Rect) {
    let mut f = frame(ui);
    let bit = 1 << target as u64;
    if !ui.is_visible() || !rect.is_positive() || f.seen & bit != 0 {
        return;
    }
    f.seen |= bit;
    if f.wanted == Some(target) {
        let screen = ui.ctx().content_rect();
        let clip = ui.clip_rect().intersect(screen);
        let free = clip.intersect(f.view.unwrap_or(screen));
        // Only what a scrolling area cuts can be brought into view.
        let scrolls = clip != screen;
        if !free.contains_rect(rect) && scrolls {
            scroll_to(ui, target, rect, clip, free, f.at_once);
        }
        f.first = Some(if scrolls { clip.top() } else { rect.top() });
        f.spot = Some(clip.intersect(rect)).filter(|r| r.is_positive());
    }
    store(ui, f);
}

/// Scrolls `rect` to the middle of `free`, the part of its area's `clip`
/// that the player doesn't cover.
fn scroll_to(ui: &Ui, target: Target, mut rect: Rect, clip: Rect, free: Rect, at_once: bool) {
    let align = match (rect.height() + 12.0 > free.height(), target) {
        (false, _) => Align::Center,
        // What there is to press comes last: the text sizes after the
        // themes, and Choose folder after a path of several lines.
        (true, Target::Look | Target::ProjectsFolder) => Align::Max,
        (true, _) => Align::Min,
    };
    if align == Align::Center {
        rect = rect.expand(6.0);
    }
    if free.is_positive() {
        rect.min.y -= free.top() - clip.top();
        rect.max.y += clip.bottom() - free.bottom();
    }
    let moves = match at_once {
        true => ScrollAnimation::none(),
        false => ui.style().scroll_animation,
    };
    ui.scroll_to_rect_animation(rect, Some(align), moves);
}

#[derive(Default)]
pub(super) struct Tours {
    session: Option<Session>,
    /// A tour Help was asked for, until what it is of shows.
    waiting: Option<Waiting>,
    options: options::Options,
    pub player: Player,
}

struct Waiting {
    topic: Topic,
    /// For how many more frames.
    left: u8,
    /// The controls the last frame drew: a sheet takes a few to draw all.
    seen: u64,
}

impl Tours {
    /// Opens the tour of `topic` as soon as what it is of shows.
    pub fn open(&mut self, topic: Topic) {
        let (left, seen) = (20, 0);
        self.waiting = Some(Waiting { topic, left, seen });
    }

    pub fn begin(&mut self, ui: &Ui, hidden: bool) {
        let mut next = Frame {
            hidden,
            ..Default::default()
        };
        if let Some(s) = &self.session {
            let view = s.stage(ui.ctx()).view;
            next.wanted = s.started.then(|| s.target());
            next.view = Some(view);
            next.at_once = self.options.quiet;
            next.head = frame(ui).head;
            if s.of_a_sheet() {
                next.floor = Some(view.bottom());
            }
        }
        store(ui, next);
    }

    /// The session of a tour of the window itself, which gives the player
    /// a strip of its own.
    fn of_window(&self) -> Option<&Session> {
        self.session.as_ref().filter(|s| !s.of_a_sheet())
    }

    /// Whether a tour of the window is open. Its areas scroll apart then,
    /// and are as they were once it is over.
    pub fn playing(&self) -> bool {
        self.of_window().is_some()
    }

    // At high zoom keep the two-row bar only for the steps that point
    // into it. That leaves room to show the whole of the others.
    pub fn show_bar(&self, ui: &Ui) -> bool {
        use Target::{Help, Peer, Settings};
        ui.ctx().content_rect().height() >= 390.
            || matches!(frame(ui).wanted, None | Some(Peer | Settings | Help))
    }

    pub fn show_list(&self, ui: &Ui) -> bool {
        let of_project = |s: &Session| s.started && s.topic != Topic::Projects;
        ui.ctx().content_rect().width() >= 610. || !self.of_window().is_some_and(of_project)
    }

    /// What is left of `rect` for the window over the player's strip.
    pub fn room(&self, ui: &Ui, rect: Rect) -> Rect {
        let Some(s) = self.of_window() else {
            return rect;
        };
        let end = s.stage(ui.ctx()).view.bottom();
        rect.with_max_y(end.min(rect.bottom()).max(rect.top() + 70.))
    }

    /// What the tour that is open points at, and the strip its player and
    /// its guide have.
    pub fn shows(&self, ctx: &Context) -> Option<[Rect; 2]> {
        let s = self.session.as_ref().filter(|s| s.started)?;
        Some([s.lit?, s.stage(ctx).strip])
    }

    /// Pauses the tour of a window that is hidden. No frame does so then, and
    /// its voice would go on to the end of the step.
    pub fn hide(&mut self) {
        if let Some(s) = self.session.as_mut().filter(|s| !s.paused) {
            s.paused = true;
            self.player.stop();
        }
    }

    pub fn show(&mut self, ui: &Ui) {
        let frame = frame(ui);
        let ctx = ui.ctx();
        let id = Id::unique("walkthrough");
        let over = sheets::besides(ctx, id);
        if let Some(topic) = frame.asked.or_else(|| self.arrived(ui, &frame, &over)) {
            self.session = Session::new(topic, frame.seen, over.clone(), ui.input(|i| i.time));
        }
        let Some(s) = &mut self.session else { return };
        // Give way to an incoming approval or a transfer, and to a list
        // that changes and takes the control away.
        if !s.goes_on(&over, frame.spot) {
            self.session = None;
            self.player.stop();
            return;
        }
        let was = (s.index, s.paused, self.options.muted, self.options.speed);
        let dt = s.elapsed(ui.input(|i| i.time));
        let leaves = s.leaves(dialogs::in_front(ui));
        if !leaves && !s.paused {
            let dt = self.player.elapsed(dt) * self.options.speed();
            s.tick(dt, self.options.manual);
        }
        s.shine(ctx, frame.spot, dt, self.options.quiet);
        let replay = match controls::show(ui, id, s, &mut self.options, self.player.failed) {
            controls::Action::Close => {
                self.session = None;
                self.player.stop();
                ctx.request_repaint();
                return;
            }
            controls::Action::Restart => true,
            controls::Action::None => false,
        };
        // After the buttons: Pause, pressed just then, would play it on.
        s.paused |= leaves;
        if replay || was != (s.index, s.paused, self.options.muted, self.options.speed) {
            self.player.stop();
            if !s.paused && !self.options.muted {
                self.player
                    .play(&s.current().clip, s.seconds, self.options.speed());
            }
            ctx.request_repaint();
        }
        if s.moves(self.options.quiet) {
            ctx.request_repaint_after(Duration::from_millis(25));
        }
    }

    /// The tour Help was asked for, once what it is of shows.
    fn arrived(&mut self, ui: &Ui, frame: &Frame, over: &[Id]) -> Option<Topic> {
        let w = self.waiting.take()?;
        let shows = w.topic.of_a_sheet() != over.is_empty();
        let all = w.seen == frame.seen && script::seen(w.topic, w.seen).next().is_some();
        if shows && all {
            return Some(w.topic);
        }
        self.waiting = w.left.checked_sub(1).map(|left| Waiting {
            left,
            seen: frame.seen,
            ..w
        });
        ui.ctx().request_repaint();
        None
    }
}
