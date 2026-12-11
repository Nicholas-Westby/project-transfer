//! How long a frame takes in each theme against Dark, outside the suite,
//! where timing cannot make it flaky: a few hundred frames of each screen
//! at 1x and 2x, the app's own work and egui's tessellation, as a window
//! spends them each frame. Run it on its own, in release:
//! `cargo test --release --test ui_frame_time -- --ignored --nocapture`.
//! A theme whose frames take more than half as long again as Dark's needs
//! its drawing reworked.

mod ui_support;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{TransferState, UiState};
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use std::time::{Duration, Instant};
use ui_support::pixels::themes;
use ui_support::{FakeBackend, NoPicker, SIZE, build, sample_preview};

/// Frames timed per theme and screen, in rounds that go through every
/// theme in turn, so a burst of other work on the computer falls on all
/// of them alike.
const FRAMES: usize = 300;
const ROUNDS: usize = 3;
/// Frames run first, so every look has made what it keeps.
const WARM: usize = 30;
/// How much longer than Dark's a theme's frames may take.
const MOST: f64 = 1.5;

/// A screen: its name, how the state is set, and whether Settings is open.
type Screen = (&'static str, fn(&mut UiState), bool);

fn none(_: &mut UiState) {}

fn preview(s: &mut UiState) {
    s.transfer = TransferState::Ready(sample_preview(s));
}

fn window(theme: ThemeChoice, (_, set, settings): Screen, ppp: f32) -> Harness<'static, App> {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.me.theme = theme;
        set(s);
    });
    let mut h = build(fake, Box::new(NoPicker), SIZE, ppp, false);
    h.run_ok();
    if settings {
        h.get_by_label("Settings").click_accesskit();
        h.run_ok();
    }
    for _ in 0..WARM {
        frame(&mut h, ppp);
    }
    h
}

/// One frame as a window spends it: the app's pass and the tessellation
/// of what it drew.
fn frame(h: &mut Harness<'static, App>, ppp: f32) -> Duration {
    let start = Instant::now();
    h.step();
    let shapes = h.output().shapes.clone();
    std::hint::black_box(h.ctx.tessellate(shapes, ppp));
    start.elapsed()
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

/// The mean and the median of `times`, in milliseconds.
fn average(times: &mut [Duration]) -> (f64, f64) {
    times.sort();
    let mean = times.iter().map(|t| ms(*t)).sum::<f64>() / times.len() as f64;
    (mean, ms(times[times.len() / 2]))
}

#[test]
#[ignore = "times frames; run it on its own, in release"]
fn every_theme_takes_at_most_half_as_long_again_as_dark() {
    let screens: [Screen; 3] = [
        ("main window", none, false),
        ("preview", preview, false),
        ("settings", none, true),
    ];
    let mut slow = Vec::new();
    println!("theme         screen         at   mean ms  median ms  median / Dark's");
    for ppp in [1.0, 2.0] {
        for screen in screens {
            let mut windows: Vec<_> = themes()
                .map(|(tag, theme)| (tag, window(theme, screen, ppp), Vec::new()))
                .collect();
            for _ in 0..ROUNDS {
                for (_, h, times) in &mut windows {
                    times.extend((0..FRAMES / ROUNDS).map(|_| frame(h, ppp)));
                }
            }
            let averages: Vec<_> = windows
                .iter_mut()
                .map(|(tag, _, times)| (*tag, average(times)))
                .collect();
            // The first of the themes is Dark.
            let (_, (_, dark)) = averages[0];
            for (tag, (mean, median)) in averages {
                let ratio = median / dark;
                println!(
                    "{tag:<13} {:<14} {ppp}x {mean:>8.2} {median:>10.2} {ratio:>10.2}",
                    screen.0
                );
                if ratio > MOST {
                    slow.push(format!(
                        "{tag}, {} at {ppp}x: {ratio:.2} times Dark",
                        screen.0
                    ));
                }
            }
        }
    }
    assert!(slow.is_empty(), "{}", slow.join("\n"));
}
