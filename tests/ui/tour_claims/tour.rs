//! The proofs of what the tours say of themselves.

use super::claims::{self, Target, Topic};
use super::commands::garden;
use super::cores::{Other, both, checks, makes, tree, write};
use super::desk::Desk;
use crate::ui_support::a11y::name;
use crate::ui_support::tours::{backend, host};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build};
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{TransferState, UiState};
use project_transfer::ui::App;
use std::path::Path;

/// Opens what `topic` is of and starts its tour there.
fn start(d: &mut Desk, topic: Topic) {
    match topic {
        Topic::Preview => {
            d.press("Push to Shed");
            d.until("the preview", |d| d.says("Ignore files…"));
            d.press("Tour · Preview");
        }
        _ => {
            d.press("Help");
            d.press("Tours");
            d.press(&format!("Start the tour {}", topic.name()));
            d.until("the tour", |d| d.on(|n| n == "Start tour").is_some());
        }
    }
    d.press("Start tour");
    d.press("Mute");
    d.press("Pause");
}

/// All that a control of the window could have changed.
fn holds(d: &Desk) -> String {
    let s: &UiState = &d.state();
    let moved = !matches!(s.transfer, TransferState::Idle | TransferState::Ready(_));
    format!(
        "{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{moved}\n{:?}",
        s.projects,
        s.me,
        s.peers.iter().map(|p| &p.peer).collect::<Vec<_>>(),
        s.command_runs.keys().collect::<Vec<_>>(),
        s.scratchpad.iter().count(),
        d.h.state().view.selected,
    )
}

/// Garden on both computers, with something to push and a command that a
/// click on its name would run at once. Every control that a step is of
/// shows.
fn ready() -> (Desk, Other) {
    let (mut d, there, garden) = both(&[("beds.txt", "roses")]);
    let water = d.command(garden, makes("Water", "wet"));
    d.run("Water");
    d.ended(water);
    std::fs::remove_dir(d.path().join("src/Garden/wet")).unwrap();
    write(&d.dir, "src/Garden/beds.txt", "roses and tulips");
    // Only what is checked for changes can have a star.
    d.act(checks(true, 15));
    d.until("the check", |d| {
        d.on(|n| n == "More ways to transfer").is_some()
    });
    d.press("More ways to transfer");
    (d, there)
}

pub fn tour_only_points() {
    let (mut d, there) = ready();
    for topic in Topic::ALL {
        let before = (holds(&d), tree(&d.dir, "src"), tree(&there.dir, "Dev"));
        start(&mut d, *topic);
        let mut seen = 0;
        loop {
            seen += 1;
            // What it points at, chosen by the pointer and by the keyboard.
            let [lit, _] = d.h.state().tour_shows(&d.h.ctx).expect("a light");
            d.click_at(lit.center());
            for key in [Key::A, Key::Delete] {
                d.key(key);
            }
            if d.on(|n| n == "Next").is_none() {
                break;
            }
            d.press("Next");
        }
        assert_eq!(seen, topic.steps().len(), "{}", topic.name());
        d.press("End tour");
        d.core.settle();
        let after = (holds(&d), tree(&d.dir, "src"), tree(&there.dir, "Dev"));
        assert_eq!(after, before, "{}", topic.name());
        // The sheet or the preview it was of.
        d.key(Key::Escape);
        assert!(!d.path().join("src/Garden/wet").exists());
    }
}

/// What a step says, as the window has to show it.
fn text(step: Target) -> String {
    let said: Vec<&str> = step.step().said.iter().map(|s| s.text).collect();
    said.join(" ")
}

/// When the last word of a step has been said, in seconds from its start.
fn spoken(step: Target) -> f64 {
    let caption = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets/tours")
        .join(step.step().name)
        .with_extension("json");
    let caption = std::fs::read(caption).unwrap();
    let caption: serde_json::Value = serde_json::from_slice(&caption).unwrap();
    let words = caption["words"].as_array().unwrap();
    words.last().unwrap()["e"].as_f64().unwrap()
}

pub fn steps_can_be_read() {
    let (mut d, ..) = garden(&[("Water", "mkdir wet")]);
    // By the window's own clock, which a frame here puts a quarter of a
    // second on.
    let now = |d: &Desk| d.h.ctx.input(|i| i.time);
    for voice in [true, false] {
        d.press("Tour · Commands");
        if !voice {
            d.press("Mute");
        }
        let mut from = now(&d);
        d.press("Start tour");
        for step in Topic::Commands.steps() {
            // Only a command that ran has a history to point at.
            if *step == Target::History {
                continue;
            }
            let said = text(*step);
            assert!(d.has(&said), "{step:?} is not in\n{}", d.all());
            while d.has(&said) && d.on(|n| n == "Restart tour").is_none() {
                d.h.step();
            }
            let shown = now(&d) - from;
            let spoken = spoken(*step);
            let fits = shown >= spoken && shown < spoken + 3.0;
            assert!(
                fits,
                "{step:?} shows for {shown} s, its voice takes {spoken}"
            );
            from = now(&d);
        }
        d.press("End tour");
    }
}

pub fn tours_are_in_the_window() {
    for topic in Topic::ALL {
        let fake = backend(topic.name());
        let mut h = build(fake, Box::new(NoPicker), SIZE, 1., false);
        host(&mut h, topic.name());
        let offers: Vec<String> = h
            .query_all_by_label_contains("Tour · ")
            .map(|n| name(&n))
            .collect();
        let own = format!("Tour · {}", topic.name());
        assert!(offers.contains(&own), "{own} is not in {offers:?}");
        h.get_by_label(&own).click_accesskit();
        h.run_steps(4);
        h.get_by_label("Start tour").click_accesskit();
        h.run_steps(4);
        // That very tour, from its first step.
        assert!(h.query_by_label(&text(topic.steps()[0])).is_some());
    }
}

pub fn film_plays_through() {
    let fake = FakeBackend::empty();
    let mut h = build(fake.clone(), Box::new(NoPicker), SIZE, 1., false);
    for name in ["Help", "Tours", "Watch Project Transfer highlights"] {
        h.get_by_label(name).click_accesskit();
        h.run_steps(4);
    }
    let short = claims::FILM.text;
    assert!(short.contains("read along"), "{short}");
    let now = |h: &Harness<'static, App>| h.ctx.input(|i| i.time);
    let mut from = now(&h);
    h.get_by_label("Watch highlights").click_accesskit();
    h.run_steps(2);
    for scene in [
        Target::Nearby,
        Target::FolderTable,
        Target::Push,
        Target::Lines,
        Target::Kinds,
        Target::Remote,
        Target::NoteSend,
    ] {
        let said = text(scene);
        let shows = |h: &Harness<'static, App>| h.query_by_label(&said).is_some();
        assert!(shows(&h), "{scene:?} doesn't show");
        while shows(&h) && h.query_by_label("Restart video").is_none() {
            h.step();
        }
        let shown = now(&h) - from;
        assert!(shown >= spoken(scene), "{scene:?} shows for {shown} s");
        from = now(&h);
    }
    h.get_by_label("Restart video");
    assert_eq!(fake.actions(), []);
}
