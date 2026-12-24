//! The guide of the tours: a small courier in the app icon's colours, who
//! stands beside what it says, looks at the control it talks about and
//! shines the lamp on its antenna at it. Drawn, so that it is sharp at
//! every size. All its parts are measured from the point between its feet,
//! in hundredths of its height, y up being negative.

use super::pen::Pen;
use egui::{Color32 as C, Painter, Pos2, Rect, Shape, Stroke, Vec2, vec2};

pub(super) const INK: C = C::from_rgb(27, 23, 59);
pub(super) const GOLD: C = C::from_rgb(255, 222, 80);
/// The icon's background from its light corner to its dark one.
const LIGHT: C = C::from_rgb(255, 233, 98);
const WARM: C = C::from_rgb(255, 172, 58);
const DEEP: C = C::from_rgb(255, 118, 32);
/// Its boots: the ink would be lost on a dark window.
const BOOT: C = C::from_rgb(98, 88, 176);

/// The lamp, from its feet.
const LAMP: Vec2 = vec2(9.0, -97.0);

/// How the guide stands at one moment.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pose {
    /// Between its feet, on the ground.
    pub feet: Pos2,
    pub tall: f32,
    /// Where it looks, from its eyes; none ahead.
    pub look: Option<Pos2>,
    /// It points there; else, it waves (`wave`, a turn of its hand) or
    /// keeps its arm down.
    pub points: bool,
    pub wave: Option<f32>,
    /// How far its eyes are shut, 0 to 1.
    pub shut: f32,
    /// How brightly its lamp shines, 0 to 1.
    pub lamp: f32,
    /// How far it has breathed in, 0 to 1.
    pub breath: f32,
}

impl Pose {
    pub fn at_rest(feet: Pos2, tall: f32) -> Pose {
        Pose {
            feet,
            tall,
            look: None,
            points: false,
            wave: None,
            shut: 0.0,
            lamp: 0.0,
            breath: 0.0,
        }
    }

    /// Where its lamp is.
    pub fn lamp_at(&self) -> Pos2 {
        self.pen(None).up(LAMP)
    }

    fn pen<'a>(&self, p: Option<&'a Painter>) -> Pen<'a> {
        Pen {
            p,
            feet: self.feet,
            unit: self.tall / 100.0,
            lift: -1.3 * self.breath,
        }
    }

    /// Which way `to` is from the guide's eyes, a unit long at most, and
    /// shorter for what is close.
    fn towards(&self, to: Pos2) -> Vec2 {
        let from = self.feet + vec2(0.0, -0.6 * self.tall);
        let way = (to - from) / self.tall;
        way / way.length().max(1.0)
    }
}

/// The guide, standing as `pose` says.
pub(super) fn guide(p: &Painter, pose: &Pose) {
    let pen = pose.pen(Some(p));
    let look = pose.look.map_or(Vec2::ZERO, |to| pose.towards(to));

    let shadow = Rect::from_center_size(pen.on(vec2(0.0, 1.0)), vec2(52.0, 8.0) * pen.unit);
    pen.add(Shape::ellipse_filled(
        shadow.center(),
        shadow.size() / 2.0,
        C::from_black_alpha(70),
    ));
    for side in [-1.0, 1.0] {
        let leg = [
            pen.on(vec2(9.0 * side, -11.0)),
            pen.on(vec2(9.5 * side, -4.0)),
        ];
        pen.limb(&leg, 6.0, WARM);
        let toe = [
            pen.on(vec2(8.0 * side, -3.0)),
            pen.on(vec2(12.5 * side, -3.0)),
        ];
        pen.limb(&toe, 3.6, BOOT);
    }
    // The arm it doesn't point with, behind it.
    let points_right = look.x >= 0.0;
    let side = if points_right { 1.0 } else { -1.0 };
    let hip = [vec2(-17.0, -33.0), vec2(-27.0, -26.0), vec2(-25.0, -17.0)];
    arm(&pen, &hip.map(|v| vec2(v.x * side, v.y)), None);

    pen.part(vec2(0.0, -24.0), vec2(40.0, 30.0), 3.4, [WARM, DEEP]);
    emblem(&pen, vec2(0.0, -20.0));

    head(&pen, pose, look);

    // Over the head, which is wider than its shoulders.
    let from = vec2(17.0 * side, -31.0);
    if pose.points {
        let way = look / look.length().max(0.01);
        // The more it points up, the further out its elbow goes: the hand
        // comes up beside its head, not in front of its face.
        let up = (-way.y).max(0.0);
        let elbow = from + vec2((9.0 + 13.0 * up) * side, 3.0 - 2.0 * up);
        arm(&pen, &[from, elbow, elbow + way * 16.0], Some(way));
    } else if let Some(turn) = pose.wave {
        let hand = vec2((41.0 + 4.0 * turn) * side, -49.0 + 1.5 * turn.abs());
        arm(&pen, &[from, vec2(37.0 * side, -30.0), hand], None);
    } else {
        arm(&pen, &hip.map(|v| vec2(-v.x * side, v.y)), None);
    }
}

/// The two ways of the app's icon, on its chest.
fn emblem(pen: &Pen<'_>, at: Vec2) {
    for way in [1.0, -1.0] {
        let y = -3.4 * way;
        let to = |x: f32, dy: f32| pen.up(at + vec2(x * way, y + dy * way));
        pen.line(&[to(-7.0, 0.0), to(6.0, 0.0)], 2.6, INK);
        pen.line(&[to(2.6, -3.2), to(6.4, 0.0), to(2.6, 3.2)], 2.6, INK);
    }
}

fn arm(pen: &Pen<'_>, joints: &[Vec2; 3], finger: Option<Vec2>) {
    let [a, b, c] = *joints;
    // Rounded at the elbow.
    let bent: Vec<Pos2> = (0..=10)
        .map(|i| {
            let t = i as f32 / 10.0;
            let (u, v) = (a + (b - a) * t, b + (c - b) * t);
            pen.up(u + (v - u) * t)
        })
        .collect();
    pen.limb(&bent, 5.0, WARM);
    let hand = pen.up(c);
    if let Some(way) = finger {
        pen.limb(&[hand, hand + way * 7.5 * pen.unit], 3.6, GOLD);
    }
    let edge = Stroke::new(pen.edge(), INK);
    pen.add(egui::epaint::CircleShape {
        center: hand,
        radius: 5.0 * pen.unit,
        fill: GOLD,
        stroke: edge,
    });
}

fn head(pen: &Pen<'_>, pose: &Pose, look: Vec2) {
    // It turns a little to where it looks.
    let turn = vec2(1.6 * look.x, 1.2 * look.y);
    let stalk: Vec<Pos2> = [vec2(1.0, -82.0), vec2(2.5, -90.0), LAMP]
        .iter()
        .map(|v| pen.up(*v))
        .collect();
    pen.limb(&stalk, 2.0, WARM);
    lamp(pen, pose.lamp);
    for side in [-1.0, 1.0] {
        pen.part(
            vec2(31.0 * side + 0.4 * turn.x, -60.0),
            vec2(9.0, 17.0),
            3.0,
            [WARM, DEEP],
        );
    }
    pen.part(vec2(0.0, -61.0), vec2(61.0, 44.0), 3.6, [LIGHT, WARM]);
    // Light from above, on the shell over the visor.
    let shine: Vec<Pos2> = (0..=8)
        .map(|i| {
            let x = -17.0 + 13.0 * i as f32 / 8.0;
            pen.up(vec2(x, -79.2 + 0.012 * (x + 4.0) * (x + 4.0)))
        })
        .collect();
    pen.line(&shine, 1.9, C::from_white_alpha(170));

    let visor = vec2(0.0, -60.0) + turn;
    pen.part(visor, vec2(48.0, 31.0), 3.6, [INK, INK]);
    for side in [-1.0, 1.0] {
        pen.add(Shape::circle_filled(
            pen.up(visor + vec2(17.5 * side + look.x, 6.2)),
            2.5 * pen.unit,
            DEEP.gamma_multiply(0.7),
        ));
        let eye = visor + vec2(10.0 * side, -2.6) + vec2(3.0 * look.x, 2.4 * look.y);
        let size = vec2(5.6 + 1.6 * pose.shut, 11.6 - 9.6 * pose.shut);
        let eye = pen.round(eye, size, 2.4);
        pen.add(Shape::convex_polygon(eye, C::WHITE, Stroke::NONE));
    }
    // The smile stays the same whether it speaks or not: one that went by
    // the words would flicker in the middle of a sentence.
    let smile: Vec<Pos2> = (-5..=5)
        .map(|i| {
            let x = i as f32 * 1.15;
            pen.up(visor + vec2(x + 1.5 * look.x, 8.4 - 0.1 * x * x + look.y))
        })
        .collect();
    pen.line(&smile, 2.3, GOLD);
}

/// The lamp at the end of the antenna, with a glow round it.
fn lamp(pen: &Pen<'_>, bright: f32) {
    let at = pen.up(LAMP);
    for (radius, strong) in [(13.0, 0.16), (9.0, 0.3)] {
        let glow = GOLD.gamma_multiply(strong * bright);
        pen.add(Shape::circle_filled(at, radius * pen.unit, glow));
    }
    let lit = DEEP.lerp_to_gamma(LIGHT, 0.35 + 0.65 * bright);
    pen.add(egui::epaint::CircleShape {
        center: at,
        radius: 4.6 * pen.unit,
        fill: lit,
        stroke: Stroke::new(pen.edge(), INK),
    });
}

/// The guide's face alone, `wide` points across, for the buttons that
/// start a tour.
pub(super) fn face(p: &Painter, middle: Pos2, wide: f32) {
    let pen = Pen {
        p: Some(p),
        feet: middle,
        unit: wide / 20.0,
        lift: 0.0,
    };
    let stalk = [pen.on(vec2(0.0, -7.0)), pen.on(vec2(1.6, -10.4))];
    pen.line(&stalk, 1.5, WARM);
    pen.add(Shape::circle_filled(stalk[1], 1.9 * pen.unit, GOLD));
    let shell = pen.round(vec2(0.0, 0.0), vec2(20.0, 15.4), 3.6);
    pen.add(Shape::convex_polygon(shell, GOLD, Stroke::NONE));
    let visor = pen.round(vec2(0.0, 0.3), vec2(15.6, 10.2), 3.6);
    pen.add(Shape::convex_polygon(visor, INK, Stroke::NONE));
    for side in [-1.0, 1.0] {
        let eye = pen.round(vec2(3.4 * side, -0.6), vec2(2.2, 4.0), 2.4);
        pen.add(Shape::convex_polygon(eye, C::WHITE, Stroke::NONE));
    }
    let smile: Vec<Pos2> = (-2..=2)
        .map(|i| pen.on(vec2(i as f32, 3.3 - 0.16 * (i * i) as f32)))
        .collect();
    pen.line(&smile, 1.0, GOLD);
}
