//! Where a tour's player and its guide stand. They have a strip of the
//! window to themselves, along its foot, so that they never cover the
//! control they talk about.

use egui::{Pos2, Rect, Vec2, pos2, vec2};

/// A window with less height or width than this gets a smaller player.
const SMALL: Vec2 = vec2(500.0, 400.0);
/// The widest the player gets: longer lines are hard to read.
const WIDEST: f32 = 700.0;
/// The guide's reach with an arm stretched out, for its height.
const REACH: f32 = 1.1;
/// The least of the window that stays in sight beside the strip. In the
/// smallest window the player then has room for three lines of words.
const LEAST_VIEW: f32 = 132.0;

/// How a window is shared out while a tour is open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stage {
    /// The player's and the guide's part of the window.
    pub strip: Rect,
    /// What is left of it.
    pub view: Rect,
    pub player: Rect,
    /// Between the guide's feet, and how tall it is; none in a window too
    /// narrow for it.
    pub guide: Option<(Pos2, f32)>,
}

/// Whether the player in `screen` is the smaller one.
pub(super) fn small(screen: Rect) -> bool {
    screen.width() < SMALL.x || screen.height() < SMALL.y
}

/// What the strip leaves free round the player.
fn edge(screen: Rect) -> f32 {
    if small(screen) { 6.0 } else { 10.0 }
}

/// The tallest a player may be in `screen`; it scrolls beyond that.
pub(super) fn tallest(screen: Rect) -> f32 {
    (screen.height() - LEAST_VIEW).max(150.0) - 2.0 * edge(screen)
}

impl Stage {
    /// Whether the player is over most of `spot`.
    pub fn hides(&self, spot: Rect) -> bool {
        self.view.intersect(spot).height() < 0.5 * spot.height()
    }

    /// The stage for a player `tall` points tall, along the foot of
    /// `screen`, or along its top for a control that is at its foot.
    pub fn new(screen: Rect, tall: f32, at_top: bool) -> Stage {
        let edge = edge(screen);
        let tall = tall.min(tallest(screen));
        let height = tall + 2.0 * edge;
        let (strip, view) = match at_top {
            true => {
                let y = screen.top() + height;
                (screen.with_max_y(y), screen.with_min_y(y))
            }
            false => {
                let y = screen.bottom() - height;
                (screen.with_min_y(y), screen.with_max_y(y))
            }
        };
        let guide = (screen.width() >= SMALL.x).then(|| tall.clamp(64.0, 124.0));
        let beside = guide.map_or(0.0, |tall| REACH * tall);
        let wide = (screen.width() - 2.0 * edge - beside).min(WIDEST);
        let left = (screen.center().x - (beside + wide) / 2.0).round();
        let player = Rect::from_min_size(
            pos2(left + beside.round(), strip.top() + edge),
            vec2(wide.floor(), tall),
        );
        let feet = pos2(left + beside / 2.0, player.bottom() - 2.0);
        Stage {
            strip,
            view,
            player,
            guide: guide.map(|tall| (feet, tall)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_and_the_guide_keep_to_their_strip_at_every_size() {
        for (w, h) in [
            (1100.0, 720.0),
            (2400.0, 1400.0),
            (900.0, 600.0),
            (733.0, 480.0),
            (550.0, 360.0),
            (450.0, 300.0),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            for (tall, at_top) in [(120.0, false), (260.0, false), (150.0, true)] {
                let s = Stage::new(screen, tall, at_top);
                assert!(screen.contains_rect(s.strip), "{w}x{h} {s:?}");
                assert!(s.strip.contains_rect(s.player), "{w}x{h} {s:?}");
                assert!(s.player.width() >= 380.0, "{w}x{h} {s:?}");
                assert_eq!(s.view.union(s.strip), screen);
                assert!(
                    s.view.height() >= LEAST_VIEW.min(h - 150.0),
                    "{w}x{h} {s:?}"
                );
                assert_eq!(s.view.intersect(s.strip).height(), 0.0);
                let Some((feet, tall)) = s.guide else {
                    assert!(w < SMALL.x);
                    continue;
                };
                // Both hands stretched out, and its lamp.
                let reach = Rect::from_min_max(
                    feet - vec2(0.55 * tall, tall),
                    feet + vec2(0.55 * tall, 0.0),
                );
                assert!(reach.right() <= s.player.left() + 1.0, "{w}x{h} {s:?}");
                assert!(reach.left() >= 0.0, "{w}x{h} {s:?}");
                assert!(s.strip.expand(1.0).contains_rect(reach), "{w}x{h} {s:?}");
            }
        }
    }
}
