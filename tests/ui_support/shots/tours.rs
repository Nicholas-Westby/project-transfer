//! The tours: what one shows before it starts, each step of each in the
//! usual window, and a step of each in small ones. `UI_SHOTS_ONLY=tour`
//! renders only these.

use super::super::tours;
use super::small::SIZES;
use super::{FakeBackend, finish, shot, shot_at, skipped, window};
use egui_kittest::kittest::Queryable;
use std::path::Path;

pub fn all(dir: &Path) {
    shot(dir, "tour-highlights-offer", FakeBackend::empty(), |h| {
        h.state_mut().offer_highlights();
    });
    shot(dir, "tour-highlights-playing", FakeBackend::empty(), |h| {
        h.state_mut().offer_highlights();
        h.run_steps(6);
        h.get_by_label("Watch highlights").click_accesskit();
        h.run_steps(12);
        h.get_by_label("Pause").click_accesskit();
    });
    shot(dir, "tour-start", FakeBackend::empty(), |h| {
        h.get_by_label("Tour · Projects").click_accesskit();
    });
    shot(dir, "tour-help", FakeBackend::seeded(), |h| {
        h.get_by_label("Help").click_accesskit();
        h.run_steps(5);
        h.get_by_label("Tours").click_accesskit();
    });
    let hidden = |name| {
        let fake = tours::backend(name);
        fake.update(|s| s.me.hide_tours = true);
        fake
    };
    shot(dir, "tour-hidden", hidden("Commands"), |_| {});
    shot(dir, "tour-hidden-setting", hidden("Settings"), |h| {
        h.get_by_label("Settings").click_accesskit();
        h.run_steps(5);
        h.get_by_label("Advanced").click_accesskit();
        h.run_steps(5);
        h.get_by_label("Show tours").scroll_to_me();
    });
    shot(dir, "tour-hidden-help", hidden("Projects"), |h| {
        h.get_by_label("Help").click_accesskit();
        h.run_steps(5);
        h.get_by_label("Project guide").click_accesskit();
    });
    for (size, points) in SIZES {
        shot_at(
            dir,
            &format!("tour-hidden-{size}"),
            hidden("Commands"),
            points,
            |_| {},
        );
    }
    shot(dir, "tour-options", FakeBackend::seeded(), |h| {
        tours::start(h, "Projects");
        h.get_by_label("Pause").click_accesskit();
        h.get_by_label("Mute").click_accesskit();
        h.run_steps(4);
        h.get_by_label("Options").click_accesskit();
    });
    for (name, steps) in tours::ALL {
        let names: Vec<_> = (1..=steps).map(|n| format!("{}-{n}", tag(name))).collect();
        if names.iter().all(|n| skipped(n)) {
            continue;
        }
        let mut h = window(tours::backend(name), super::SIZE);
        tours::host(&mut h, name);
        tours::start(&mut h, name);
        for (i, shown) in names.iter().enumerate() {
            if i > 0 {
                h.get_by_label("Next").click_accesskit();
            }
            // The light has reached the control, and some of it is said.
            h.run_steps(10);
            finish(dir, shown, &mut h);
        }
    }
    for (size, points) in SIZES {
        for (name, _) in tours::ALL {
            if (name, size) == ("Preview", "450x300") {
                // Its two buttons leave no room for the tour's.
                continue;
            }
            let shown = format!("{}-{size}", tag(name));
            shot_at(dir, &shown, tours::backend(name), points, |h| {
                tours::host(h, name);
                tours::start(h, name);
                h.get_by_label("Next").click_accesskit();
                h.run_steps(10);
            });
        }
    }
}

/// What a tour's pictures are called.
fn tag(name: &str) -> String {
    let first = name.split(' ').next().unwrap_or_default();
    format!("tour-{}", first.to_lowercase())
}
