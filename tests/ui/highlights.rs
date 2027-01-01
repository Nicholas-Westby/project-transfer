use super::tours::click;
use crate::ui_support::{
    FakeBackend, NoPicker, SIZE, build, shots::home::listed, with_pair_prompt,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::ui::App;

type Window = Harness<'static, App>;

#[test]
fn welcome_is_optional_and_plays_with_no_project_or_peer() {
    let f = FakeBackend::empty();
    let mut h = build(f.clone(), Box::new(NoPicker), SIZE, 1., false);
    h.state_mut().offer_highlights();
    h.run_steps(8);
    h.get_by_label("Welcome to Project Transfer");
    click(&mut h, "Skip");
    assert!(h.query_by_label("Watch highlights").is_none());
    for name in [
        "Help",
        "Tours",
        "Watch Project Transfer highlights",
        "Watch highlights",
        "Pause",
    ] {
        click(&mut h, name);
    }
    h.get_by_label("Resume");
    for title in [
        "Match the folders",
        "Send changes there",
        "Leave a file alone",
        "Choose a kind",
        "Let another computer run it",
        "Send a copy",
    ] {
        click(&mut h, "Next");
        h.get_by_label(title);
    }
    click(&mut h, "Resume");
    f.update(with_pair_prompt);
    h.run_steps(6);
    assert!(h.query_by_label("End video").is_none());
    assert!(f.actions().is_empty());
}

#[test]
fn a_request_takes_no_welcome_away() {
    let f = FakeBackend::empty();
    let mut h = build(f.clone(), Box::new(NoPicker), SIZE, 1., false);
    h.state_mut().offer_highlights();
    h.run_steps(8);
    f.update(with_pair_prompt);
    h.run_steps(6);
    h.get_by_label("Decline");
    assert!(h.query_by_label("Watch highlights").is_none());
    f.update(|s| s.pair_prompt = None);
    h.run_steps(6);
    click(&mut h, "Skip");
    h.run_steps(6);
    assert!(h.query_by_label("Watch highlights").is_none());
}

/// The film from Help, playing.
fn playing(f: std::sync::Arc<FakeBackend>) -> Window {
    let mut h = build(f, Box::new(NoPicker), SIZE, 1., false);
    h.state_mut().offer_highlights();
    h.run_steps(8);
    click(&mut h, "Watch highlights");
    h
}

#[test]
fn escape_closes_the_options_before_it_ends_the_film() {
    let mut h = playing(FakeBackend::empty());
    click(&mut h, "Options");
    h.get_by_label("Pause after each step");
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    assert!(h.query_by_label("Pause after each step").is_none());
    h.get_by_label("End video");
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    assert!(h.query_by_label("End video").is_none());
}

/// The film points at nothing in the window, so the page behind it stays
/// where its user had it.
#[test]
fn the_page_behind_the_film_stays_where_it_is() {
    let size = [900., 600.];
    let mut h = build(FakeBackend::seeded(), Box::new(NoPicker), size, 1., false);
    h.run_steps(4);
    let at = |h: &Window| h.get_by_label("Add command").rect().top();
    let first = at(&h);
    h.hover_at(egui::pos2(600., 400.));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0., -60.),
        source: egui::MouseWheelSource::Unknown,
        phase: egui::TouchPhase::Move,
        modifiers: Default::default(),
    });
    h.run_steps(12);
    let scrolled = at(&h);
    assert!(scrolled < first - 10., "{first} {scrolled}");
    h.state_mut().offer_highlights();
    h.run_steps(8);
    h.get_by_label("Watch highlights");
    assert_eq!(at(&h), scrolled);
    click(&mut h, "Skip");
    assert_eq!(at(&h), scrolled);
}

#[test]
fn replay_from_settings_keeps_the_open_settings_and_search() {
    let f = FakeBackend::empty();
    let mut h = build(f.clone(), Box::new(NoPicker), SIZE, 1., false);
    click(&mut h, "Settings");
    click(&mut h, "Advanced");
    h.get_by_label("Watch Project Transfer highlights");
    h.get_by_label("Search settings").focus();
    h.run_steps(2);
    h.get_by_label("Search settings").type_text("intro video");
    h.run_steps(5);
    click(&mut h, "Watch Project Transfer highlights");
    click(&mut h, "Watch highlights");
    click(&mut h, "End video");
    h.get_by_label("Save settings");
    assert_eq!(
        h.get_by_label("Search settings").value().as_deref(),
        Some("intro video")
    );
    assert!(f.actions().is_empty());
}

#[test]
fn hiding_tours_also_hides_the_highlights() {
    let f = FakeBackend::empty();
    f.update(|s| s.me.hide_tours = true);
    let mut h = build(f, Box::new(NoPicker), SIZE, 1., false);
    h.state_mut().offer_highlights();
    h.run_steps(6);
    assert!(h.query_by_label("Watch highlights").is_none());
    click(&mut h, "Help");
    assert!(h.query_by_label("Tours").is_none());
}

#[test]
fn transfers_from_help_has_all_five_steps_even_when_the_bar_is_folded() {
    let f = listed(0);
    let mut h = build(f.clone(), Box::new(NoPicker), SIZE, 1., false);
    h.get_by_label("More ways to transfer");
    for name in [
        "Home",
        "Help",
        "Tours",
        "Start the tour Transfers",
        "Start tour",
    ] {
        click(&mut h, name);
    }
    h.get_by_label_contains("Transfers  ·  1 of 5");
    click(&mut h, "End tour");
    h.get_by_label("More ways to transfer");
    assert!(f.actions().is_empty());
}

/// The smallest window at a text size of 200 percent, or a small one.
#[test]
fn a_low_window_shows_the_words_and_all_buttons() {
    for size in [[450., 300.], [600., 400.]] {
        let mut h = build(FakeBackend::empty(), Box::new(NoPicker), size, 1., false);
        h.state_mut().offer_highlights();
        h.run_steps(8);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
        let inside = |h: &Window, name: &str| {
            let rect = h.get_by_label_contains(name).rect();
            assert!(window.contains_rect(rect), "{size:?}: {name} at {rect}");
            rect
        };
        let words = inside(&h, "See two computers work together");
        let watch = inside(&h, "Watch highlights");
        assert!(words.bottom() < watch.top(), "{words} {watch}");
        inside(&h, "Skip");
        click(&mut h, "Watch highlights");
        let words = inside(&h, "Open Project Transfer on your other computer");
        for name in ["Pause", "Next", "End video", "Options"] {
            let button = inside(&h, name);
            assert!(!button.intersects(words), "{size:?}: {name} over the words");
        }
    }
}

/// The tours of a project start on one of the group that shows, or the list
/// would swap to another group.
#[test]
fn a_tour_from_home_stays_in_the_group_that_shows() {
    use project_transfer::model::project_groups::{ARCHIVE, GroupEdit};
    let f = FakeBackend::seeded();
    f.update(|s| {
        let edit = GroupEdit::Create {
            id: uuid::Uuid::from_u128(90),
            name: ARCHIVE.into(),
            into: None,
            projects: vec![s.projects[0].id],
        };
        s.me.project_groups.apply(edit).unwrap();
    });
    let mut h = build(f.clone(), Box::new(NoPicker), SIZE, 1., false);
    let names = [
        "Home",
        "Help",
        "Tours",
        "Start the tour Folders",
        "Start tour",
    ];
    for name in names {
        click(&mut h, name);
    }
    h.get_by_label_contains("Folders  ·  1 of");
    assert!(f.actions().is_empty(), "{:?}", f.actions());
}
