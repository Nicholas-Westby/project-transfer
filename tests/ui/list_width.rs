//! How wide the project list is: small, medium, as wide as the longest
//! name, or as dragged, chosen in Settings, and always leaving the project
//! beside it its room.

use crate::ui_support::drawn::cut;
use crate::ui_support::list::{at, list_width, named, with};
use crate::ui_support::seed::now_ms;
use crate::ui_support::{FakeBackend, SIZE, SMALLEST, ui_harness};
use egui::Vec2;
use egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, Checked};
use project_transfer::model::ListWidth;
use project_transfer::transfer::check::{Found, Newer};
use project_transfer::ui::App;
use std::sync::Arc;
use uuid::Uuid;

/// Too long for a small or medium list, short enough to fit in full at
/// SIZE.
const LONG: &str = "a-name-far-too-long-for-a-list-of-medium-width";
/// Too long for any list.
const ENDLESS: &str = "a-name-so-long-that-no-window-could-give-the-list-room-for-all-of-it";

fn is_cut(h: &Harness<'static, App>, name: &str) -> bool {
    cut(h).iter().any(|t| t == name)
}

#[test]
fn small_and_medium_are_set_widths() {
    for (width, want) in [(ListWidth::Small, 230.0), (ListWidth::Medium, 300.0)] {
        let h = at(with(width), SIZE);
        assert_eq!(list_width(&h), want, "{width:?}");
    }
}

#[test]
fn fit_content_shows_every_name_in_full() {
    let h = at(named(ListWidth::Medium, LONG), SIZE);
    assert!(is_cut(&h, LONG), "a medium list cuts it");
    let mut h = at(named(ListWidth::FitContent, LONG), SIZE);
    assert!(!is_cut(&h, LONG));
    let wide = list_width(&h);
    assert!(wide > 300.0, "{wide}");
    // Ticking puts a box before each name. The list left room for it, so
    // it keeps its width.
    h.get_by_label("Select").click();
    h.run();
    assert!(!is_cut(&h, LONG));
    assert_eq!(list_width(&h), wide);
}

/// The seed's seed-catalog, only on the other computer, renamed LONG.
fn long_remote() -> Arc<FakeBackend> {
    let fake = with(ListWidth::FitContent);
    fake.update(|s| {
        let catalog = s.remote_projects.get_mut(&Uuid::from_u128(12)).unwrap();
        catalog.name = LONG.into();
    });
    fake
}

#[test]
fn fit_content_counts_projects_only_on_the_other_computer() {
    let mut h = at(long_remote(), SIZE);
    assert!(!is_cut(&h, LONG), "cut beside its Pull button");
    h.get_by_label("Select").click();
    h.run();
    assert!(!is_cut(&h, LONG), "cut beside its box");
    // Not listed while the other computer is offline.
    let offline = long_remote();
    offline.update(|s| s.peers[0].online = false);
    assert_eq!(list_width(&at(offline, SIZE)), 230.0);
}

#[test]
fn fit_content_leaves_room_for_a_mark_and_the_scroll_bar() {
    let fake = named(ListWidth::FitContent, LONG);
    let tide = Uuid::from_u128(11);
    fake.update(|s| {
        s.me.watch.starred = vec![tide];
        let found = Ok(Found::Newer(Newer {
            here: 12,
            there: 340,
            description: None,
        }));
        let at_ms = now_ms() - 60_000;
        s.changes.checked.insert(
            tide,
            Checked {
                at_ms,
                found,
                list: Default::default(),
            },
        );
        // Enough to scroll.
        let first = s.projects[0].clone();
        for n in 0..30 {
            let mut p = first.clone();
            p.id = Uuid::from_u128(1000 + n);
            p.name = format!("project-{n}");
            s.projects.push(p);
        }
    });
    let mut h = at(fake, SIZE);
    let last = h.get_by_label("project-29").rect();
    assert!(last.bottom() > SIZE[1], "the list doesn't scroll: {last:?}");
    assert!(!is_cut(&h, LONG));
    // Its box takes the room a plain row leaves spare.
    h.get_by_label("Select").click();
    h.run();
    assert!(!is_cut(&h, LONG));
}

#[test]
fn short_names_fit_in_a_small_list() {
    let h = at(with(ListWidth::FitContent), SIZE);
    assert_eq!(list_width(&h), 230.0);
}

#[test]
fn the_project_beside_the_list_keeps_600_points() {
    let h = at(named(ListWidth::FitContent, ENDLESS), SMALLEST);
    assert_eq!(list_width(&h), SMALLEST[0] - 600.0);
    assert!(is_cut(&h, ENDLESS));
    let h = at(with(ListWidth::Resizable(800.0)), SIZE);
    assert_eq!(list_width(&h), SIZE[0] - 600.0);
}

#[test]
fn a_dragged_width_comes_back_when_the_window_has_room() {
    let mut h = at(with(ListWidth::Resizable(480.0)), SMALLEST);
    assert_eq!(list_width(&h), 300.0);
    h.set_size(Vec2::from(SIZE));
    h.run();
    assert_eq!(list_width(&h), 480.0);
}

#[test]
fn a_width_that_makes_no_sense_shows_small() {
    for w in [f32::NAN, f32::INFINITY, -5.0, 0.0] {
        let h = at(with(ListWidth::Resizable(w)), SIZE);
        assert_eq!(list_width(&h), 230.0, "{w}");
    }
}

const CHOICES: [&str; 4] = ["Small", "Medium", "Fit content", "Resizable"];

fn open_settings(fake: Arc<FakeBackend>) -> Harness<'static, App> {
    let mut h = ui_harness(fake);
    h.get_by_label("Settings").click();
    h.run();
    h
}

fn choose(h: &mut Harness<'static, App>, choice: &str) {
    h.get_by_label(choice).click();
    h.run();
}

#[test]
fn settings_choose_the_width_and_the_list_takes_it_at_once() {
    let fake = FakeBackend::seeded();
    let mut h = open_settings(fake.clone());
    choose(&mut h, "Medium");
    assert_eq!(fake.actions(), [Action::SetListWidth(ListWidth::Medium)]);
    // Before the settings have it.
    assert_eq!(list_width(&h), 300.0);
    // Resizable starts from the width shown, so nothing moves.
    choose(&mut h, "Resizable");
    choose(&mut h, "Fit content");
    choose(&mut h, "Small");
    assert_eq!(
        fake.actions()[1..],
        [
            Action::SetListWidth(ListWidth::Resizable(300.0)),
            Action::SetListWidth(ListWidth::FitContent),
            Action::SetListWidth(ListWidth::Small),
        ]
    );
    assert_eq!(list_width(&h), 230.0);
    // The width chosen already sends nothing.
    choose(&mut h, "Small");
    assert_eq!(fake.actions().len(), 4);
}

#[test]
fn a_saved_width_takes_over_from_the_one_asked_for() {
    let fake = FakeBackend::seeded();
    let mut h = open_settings(fake.clone());
    choose(&mut h, "Medium");
    // Saved, as the core does.
    fake.update(|s| s.me.list_width = ListWidth::Medium);
    h.run();
    // From then on the settings rule.
    fake.update(|s| s.me.list_width = ListWidth::Resizable(260.0));
    h.run();
    assert_eq!(list_width(&h), 260.0);
}

#[test]
fn a_dragged_width_too_wide_for_the_window_stays_chosen() {
    // The window leaves the list 700 points, so it shows narrower.
    let fake = with(ListWidth::Resizable(900.0));
    let mut h = open_settings(fake.clone());
    let on = h.get_by_label("Resizable").accesskit_node().toggled();
    assert_eq!(on, Some(Toggled::True));
    // Choosing it again keeps the width for a wider window.
    choose(&mut h, "Resizable");
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}

#[test]
fn settings_show_the_width_in_use() {
    let widths = [
        ListWidth::Small,
        ListWidth::Medium,
        ListWidth::FitContent,
        ListWidth::Resizable(320.0),
    ];
    for (width, chosen) in widths.into_iter().zip(CHOICES) {
        let h = open_settings(with(width));
        for choice in CHOICES {
            let on = h.get_by_label(choice).accesskit_node().toggled() == Some(Toggled::True);
            assert_eq!(on, choice == chosen, "{choice} with {width:?}");
        }
        // Only a resizable list has an edge to drag, which the sheet tells.
        let told = h
            .query_by_label_contains("Drag the list's right edge")
            .is_some();
        assert_eq!(told, chosen == "Resizable", "{width:?}");
    }
}
