//! A tour that is open: which step it is at, what its guide looks at and
//! how the two move.

use super::guide::Pose;
use super::script::{self, Take};
use super::stage::Stage;
use super::{Target, Topic};
use crate::ui::rows;
use egui::{Context, Id, Pos2, Rect};

/// How tall the player is taken to be until it is drawn.
const TALL: f32 = 134.0;
/// How long the guide waves as a tour opens.
const WAVES: f64 = 1.8;

pub(super) struct Session {
    /// None for the animated highlights, which use no live controls.
    pub topic: Option<Topic>,
    pub steps: Vec<(Target, Take)>,
    pub index: usize,
    pub started: bool,
    pub focus_pause: bool,
    /// The mark the keyboard pressed last, while it is still on it.
    pub pressed: Option<Id>,
    pub paused: bool,
    /// The window was in front in the last frame.
    front: bool,
    pub seconds: f32,
    /// How tall the player came out.
    pub tall: f32,
    /// The player stands at the top of the window: the control is at its
    /// foot. `turned` counts how often this step had it change.
    pub at_top: bool,
    turned: u8,
    /// What the lamp shines on, on its way to the control.
    pub lit: Option<Rect>,
    /// Where the control was in the last frame, and for how many frames it
    /// has been there.
    spot: Option<Rect>,
    rests: u8,
    opened: f64,
    last: f64,
    /// The sheets it was opened over.
    over: Vec<Id>,
    /// Frames in a row without the control it points at.
    lost: u8,
}

impl Session {
    /// The tour of `topic`, of the controls that show. None without any.
    pub fn new(topic: Topic, seen: u64, over: Vec<Id>, now: f64) -> Option<Session> {
        let steps: Vec<_> = script::seen(topic, seen).map(|t| (t, t.take())).collect();
        (!steps.is_empty()).then(|| Self::with_steps(Some(topic), steps, over, now))
    }

    pub fn highlights(over: Vec<Id>, now: f64) -> Self {
        let steps = super::highlights::SCENES
            .iter()
            .map(|&t| (t, t.take()))
            .collect();
        Self::with_steps(None, steps, over, now)
    }

    /// Whether this is the offer of the highlights over the plain window. It
    /// comes again once what took its place is gone: a computer that asks to
    /// pair just then takes no welcome away.
    pub fn welcomes(&self) -> bool {
        self.topic.is_none() && !self.started && self.over.is_empty()
    }

    fn with_steps(
        topic: Option<Topic>,
        steps: Vec<(Target, Take)>,
        over: Vec<Id>,
        now: f64,
    ) -> Self {
        Session {
            topic,
            steps,
            index: 0,
            started: false,
            focus_pause: false,
            pressed: None,
            paused: true,
            front: true,
            seconds: 0.,
            tall: TALL,
            at_top: false,
            turned: 0,
            lit: None,
            spot: None,
            rests: 0,
            opened: now,
            last: now,
            over,
            lost: 0,
        }
    }

    pub fn of_a_sheet(&self) -> bool {
        !self.over.is_empty()
    }

    pub fn target(&self) -> Target {
        self.steps[self.index].0
    }

    pub fn current(&self) -> &Take {
        &self.steps[self.index].1
    }

    pub fn finished(&self) -> bool {
        self.seconds >= self.current().clip.duration()
    }

    pub fn select(&mut self, index: usize) {
        self.index = index;
        self.seconds = 0.;
        self.turned = 0;
    }

    pub fn stage(&self, ctx: &Context) -> Stage {
        Stage::new(ctx.content_rect(), self.tall, self.at_top)
    }

    pub fn elapsed(&mut self, now: f64) -> f32 {
        let dt = (now - self.last).max(0.) as f32;
        self.last = now;
        dt
    }

    pub fn tick(&mut self, dt: f32, manual: bool) {
        self.seconds += dt;
        if self.finished() {
            if manual || self.index + 1 == self.steps.len() {
                self.paused = true;
                self.seconds = self.current().clip.duration();
            } else {
                self.select(self.index + 1);
            }
        }
    }

    /// Whether the window has just gone from the front, which pauses the tour.
    /// Being behind another one doesn't: that would undo Resume a frame after
    /// it was pressed, for as long as a system is wrong about the window.
    pub fn leaves(&mut self, front: bool) -> bool {
        std::mem::replace(&mut self.front, front) && !front
    }

    /// Whether what it is of still shows, with nothing over it. A control
    /// may miss a frame, as when a sheet is laid out anew.
    pub fn goes_on(&mut self, over: &[Id], spot: Option<Rect>) -> bool {
        let lost = self.topic.is_some() && self.started && spot.is_none();
        self.lost = if lost { self.lost + 1 } else { 0 };
        self.over == over && self.lost < 4
    }

    /// Moves the light to `spot`, at once with `quiet`, and the player out
    /// of its way where scrolling hasn't brought it from under that.
    pub fn shine(&mut self, ctx: &Context, spot: Option<Rect>, dt: f32, quiet: bool) {
        let Some(spot) = spot else { return };
        self.rests = match self.spot == Some(spot) {
            true => self.rests.saturating_add(1),
            false => 0,
        };
        self.spot = Some(spot);
        if self.of_a_sheet() && self.turned < 2 && self.stage(ctx).hides(spot) {
            if self.rests < 3 {
                ctx.request_repaint();
            } else {
                (self.at_top, self.rests) = (!self.at_top, 0);
                self.turned += 1;
                rows::again(ctx, "a tour's player moved out of the way");
            }
        }
        let near = |a: Rect| (a.min - spot.min).length() + (a.max - spot.max).length() < 1.;
        self.lit = match self.lit {
            Some(lit) if !quiet && !near(lit) => {
                let part = 1. - (-14. * dt.min(0.1)).exp();
                Some(lit.lerp_towards(&spot, part))
            }
            _ => Some(spot),
        };
        if self.lit != Some(spot) {
            ctx.request_repaint();
        }
    }

    /// Whether the guide stands still until something is pressed.
    pub fn moves(&self, quiet: bool) -> bool {
        !self.paused || (!quiet && !self.started && self.last - self.opened < WAVES)
    }

    /// How its guide stands at `feet`, `tall` points tall. `quiet` keeps
    /// it from moving by itself.
    pub fn pose(&self, feet: Pos2, tall: f32, quiet: bool) -> Pose {
        let mut pose = Pose::at_rest(feet, tall);
        let since = self.last - self.opened;
        if !self.started {
            let turn = (since * 9.).sin() as f32;
            pose.wave = Some(if quiet || since >= WAVES { 0. } else { turn });
            pose.lamp = 0.4;
            return pose;
        }
        pose.look = self.lit.map(|r| r.center());
        pose.points = self.lit.is_some();
        pose.lamp = 0.8;
        if !quiet && !self.paused {
            // Slowly, through the whole phrase: a lamp that went by the
            // words would flicker in the middle of a sentence.
            let slow =
                |every: f32| 0.5 - 0.5 * (self.seconds * std::f32::consts::TAU / every).cos();
            pose.lamp = 0.65 + 0.35 * slow(2.);
            pose.breath = slow(3.);
            // A blink every few seconds, an eighth of one long.
            let at = (since % 3.7) as f32 / 0.13;
            pose.shut = (1. - (2. * at - 1.).abs()).max(0.);
        }
        pose
    }
}
