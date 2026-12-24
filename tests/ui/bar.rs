//! The bar at the top, at every width. Whether it takes one row or two goes
//! by what it has to say now, and not by how it was the frame before: what
//! leaves its place for a frame loses the keyboard.

use super::keeps_keyboard::on;
use crate::ui_support::a11y::{focused_name, name, nodes, takes_focus};
use crate::ui_support::seed::now_ms;
use crate::ui_support::{FakeBackend, NoPicker, SMALLEST, build, remote};
use egui::Rect;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{UiState, UpdateState, UpdateStep};
use project_transfer::ui::App;
use project_transfer::ui::window::draw_buttons;
use std::sync::Arc;

type H = Harness<'static, App>;

const ME: &str = "Studio Amber Otter";
const PEER: &str = "Desktop Swift Heron";
const ATTIC: &str = "Attic Mac mini by the Door";
const WORKSHOP: &str = "Workshop Desktop Rowan 7";
const FAR: &str = "Study Virtual Machine Mighty Tiger, Second From the Left";
/// Between two things side by side.
const GAP: f32 = 8.0;
/// How far a place may be off, as egui rounds it to whole pixels.
const SLACK: f32 = 1.0;

fn offline(s: &mut UiState) {
    s.peers[0].online = false;
    s.peers[0].last_seen_ms = Some(now_ms() - 13 * 3_600_000);
}

fn offered() -> UpdateState {
    UpdateState::Available("9.9.9".into())
}

fn under_way() -> UpdateState {
    UpdateState::Updating {
        version: "9.9.9".into(),
        step: UpdateStep::Building,
        detail: String::new(),
    }
}

/// `wide` points, with the window's own buttons, an update to tell of and
/// commands that `peer` runs for this computer.
fn window(me: &str, peer: &str, update: UpdateState, wide: f32) -> (Arc<FakeBackend>, H) {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        remote::offered(s, "op read token");
        s.me.name = me.into();
        s.peers[0].peer.name = peer.into();
        s.update = update;
    });
    let mut h = build(fake.clone(), Box::new(NoPicker), [wide, 480.0], 1.0, false);
    draw_buttons(&h.ctx);
    h.run_ok();
    (fake, h)
}

fn sized(h: &mut H, wide: f32) {
    h.set_size([wide, 480.0].into());
    h.run_ok();
}

/// All the bar has to read or click, and where.
fn bar(h: &H) -> Vec<(String, Rect)> {
    let under = h.get_by_label("Projects").rect().top();
    let parts = nodes(h).into_iter().filter_map(|n| {
        let node = n.accesskit_node();
        let b = node
            .bounding_box()
            .filter(|_| node.role() != Role::TextRun)?;
        let at = [b.x0, b.y0, b.x1, b.y1].map(|x| x as f32);
        let at = Rect::from_min_max([at[0], at[1]].into(), [at[2], at[3]].into());
        let shown = at.is_positive() && at.bottom() < under && !name(&n).is_empty();
        shown.then(|| (name(&n), at))
    });
    parts.collect()
}

/// A link left over from a wider window would hold it on two rows.
#[test]
fn it_goes_by_the_width_the_window_has_now() {
    let widths = [1100.0, SMALLEST[0], 733.0, 600.0, 450.0];
    let mut out = Vec::new();
    for (peer, gone) in [(PEER, false), (PEER, true), (FAR, false)] {
        let at = |from: f32, to: f32| {
            let (fake, mut h) = window(ME, peer, offered(), from);
            if gone {
                fake.update(offline);
                h.run_ok();
            }
            sized(&mut h, to);
            bar(&h)
        };
        for to in widths {
            let opened = at(to, to);
            for from in widths.into_iter().filter(|from| *from != to) {
                if at(from, to) != opened {
                    out.push(format!("{peer:.8}, gone {gone}: {from} to {to}"));
                }
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}

#[test]
fn everything_in_it_has_its_place_at_every_width() {
    const STEP: f32 = 5.0;
    let mut out = Vec::new();
    for (me, peer, update, gone) in [
        (ME, PEER, offered(), false),
        (ME, PEER, under_way(), true),
        ("Desk", FAR, under_way(), false),
        (FAR, PEER, UpdateState::Off, true),
    ] {
        let (fake, mut h) = window(me, peer, update, 1500.0);
        if gone {
            fake.update(offline);
        }
        let mut usual = None;
        let mut least = f32::INFINITY;
        for step in 0..=214_u8 {
            let wide = 1500.0 - STEP * f32::from(step);
            sized(&mut h, wide);
            let all = bar(&h);
            let mut say = |what: String| {
                out.push(format!("{me:.8}, {peer:.8}, at {wide}: {what}"));
            };
            let at = |of: &str| all.iter().find(|(name, _)| name.starts_with(of)).unwrap().1;
            let edge = wide - at("Close window").right();
            let usual = *usual.get_or_insert(edge);
            if (edge - usual).abs() > SLACK {
                say(format!("its end is {edge} from the edge, not {usual}"));
            }
            for (i, (a, at)) in all.iter().enumerate() {
                for (b, by) in &all[i + 1..] {
                    let both = at.intersect(*by);
                    if both.width() > SLACK && both.height() > SLACK {
                        say(format!("{a:.20} {at} lies over {b:.20} {by}"));
                    }
                }
            }
            let status = at(if gone { "Offline" } else { "Online" });
            let version = at(concat!("v", env!("CARGO_PKG_VERSION")));
            if (status.center().y - version.center().y).abs() < 8.0 {
                least = least.min(version.left() - status.right());
            }
        }
        if least > GAP + STEP + SLACK {
            let free = format!("{least} points free on one row, and still it took two");
            out.push(format!("{me:.8}, {peer:.8}: {free}"));
        }
    }
    let first: Vec<_> = out.iter().take(12).map(String::as_str).collect();
    assert!(out.is_empty(), "{}:\n{}", out.len(), first.join("\n"));
}

/// One laid out by what it said the frame before ran out of the window.
#[test]
fn the_first_frame_after_a_change_has_everything_in_its_place() {
    let mut out = Vec::new();
    for (me, peer) in [(ME, PEER), (ATTIC, WORKSHOP), (ME, FAR)] {
        for wide in (640..=1160).step_by(20) {
            let wide = wide as f32;
            let (opened, mut wanted) = window(me, peer, offered(), wide);
            opened.update(offline);
            wanted.run_ok();
            sized(&mut wanted, wide);
            let (fake, mut h) = window(me, peer, offered(), wide);
            fake.update(offline);
            h.step();
            if bar(&h) != bar(&wanted) {
                out.push(format!("{peer:.8} at {wide}"));
            }
        }
    }
    assert!(out.is_empty(), "{}: {}", out.len(), out.join(", "));
}

/// The Update button, by what it says in the room it has.
fn update(h: &H) -> Option<String> {
    let mut all = nodes(h).into_iter().filter(takes_focus).map(|n| name(&n));
    all.find(|of| of.starts_with("Update"))
}

#[test]
fn update_keeps_the_keyboard_wherever_it_stays() {
    let mut lost = Vec::new();
    let mut tried = 0;
    let mut check = |h: &mut H, what: String| {
        h.run_steps(2);
        let Some(now) = update(h) else { return };
        tried += 1;
        if focused_name(h) != now {
            lost.push(format!("{what}: on {:?}", focused_name(h)));
        }
    };
    // It takes more to say when an offline computer was last seen.
    for (me, peer) in [(ME, PEER), (ATTIC, WORKSHOP)] {
        for wide in (760..=1000).step_by(10) {
            let (fake, mut h) = window(me, peer, offered(), wide as f32);
            let Some(of) = update(&h) else { continue };
            on(&mut h, &of);
            fake.update(offline);
            h.run_ok();
            check(&mut h, format!("{peer} goes offline at {wide}"));
        }
    }
    // A name that was cut short has room again.
    for wide in (900..=1200).step_by(20) {
        let (fake, mut h) = window(ME, FAR, offered(), 600.0);
        fake.update(offline);
        h.run_ok();
        let of = update(&h).expect("an Update button at 600");
        on(&mut h, &of);
        sized(&mut h, wide as f32);
        check(&mut h, format!("600 to {wide}"));
    }
    assert!(lost.is_empty(), "{} lost:\n{}", lost.len(), lost.join("\n"));
    assert!(tried >= 25, "only {tried}");
}
