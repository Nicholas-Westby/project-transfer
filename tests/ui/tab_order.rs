//! Tab and screen readers go through the window in reading order: left to
//! right along a row, a row before the one under it, and Cancel before
//! the button that goes ahead.

use crate::ui_support::a11y::{dialogs, focused, focused_name, name, nodes};
use crate::ui_support::{FakeBackend, SIZE, build};
use egui::accesskit::Role;
use egui::{Key, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{OutgoingPairView, PairState, UiState};
use project_transfer::model::ListWidth;
use project_transfer::ui::App;

type H = Harness<'static, App>;

fn app(set: impl FnOnce(&mut UiState)) -> H {
    app_in(SIZE, set)
}

fn app_in(size: [f32; 2], set: impl FnOnce(&mut UiState)) -> H {
    let fake = FakeBackend::seeded();
    fake.update(set);
    let mut h = build(
        fake,
        Box::new(crate::ui_support::NoPicker),
        size,
        1.0,
        false,
    );
    h.run_ok();
    h
}

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_ok();
}

/// Every stop Tab makes, once round: its name and where it is.
fn stops(h: &mut H) -> Vec<(String, Rect)> {
    let mut seen: Vec<(String, Rect)> = Vec::new();
    for _ in 0..120 {
        press(h, Key::Tab);
        let Some(at) = focused(h).map(|n| (name(&n).trim().to_string(), n.rect())) else {
            continue;
        };
        if seen.first() == Some(&at) {
            break;
        }
        seen.push(at);
    }
    seen
}

/// Fails unless `names` come in that order among `stops`.
fn in_order(stops: &[(String, Rect)], names: &[&str]) {
    let all: Vec<&str> = stops.iter().map(|(n, _)| n.as_str()).collect();
    let mut from = 0;
    for want in names {
        let found = all[from..].iter().position(|n| n == want);
        let at =
            found.unwrap_or_else(|| panic!("{want} doesn't follow {:?} in {all:#?}", &all[..from]));
        from += at + 1;
    }
}

#[test]
fn tab_goes_through_the_main_window_in_reading_order() {
    let mut h = app(|_| {});
    let stops = stops(&mut h);
    let bar = [
        "Studio Amber Otter, rename this computer",
        "Desktop Swift Heron, choose a computer",
        "Settings",
        "Help",
    ];
    h.get_by_label("Project Transfer");
    if !cfg!(target_os = "macos") {
        in_order(
            &stops,
            &[
                "Help",
                "Minimize window",
                "Maximize window",
                "Close window",
                "Sort",
            ],
        );
    }
    let list = [
        "Sort",
        "Select",
        "garden-planner",
        "tide-tables",
        "Pull seed-catalog",
    ];
    let top = [
        "New project",
        "garden-planner, rename project",
        "Star",
        "Delete project",
        "Description",
    ];
    let folders = [
        "More for app",
        "More for plant-data",
        "Choose folder for docs",
        "More for docs",
    ];
    let commands = [
        "Add command",
        "Stop Install git hooks",
        "Edit Install git hooks",
        "Delete Install git hooks",
        "Run Fetch dependencies",
        "Edit Fetch dependencies",
    ];
    let all = [
        &bar[..],
        &list,
        &top,
        &commands,
        &["Delete Fetch dependencies"],
        &folders,
        &["Activity"],
    ]
    .concat();
    in_order(&stops, &all);
}

#[test]
fn along_a_row_tab_goes_left_to_right() {
    // Tall enough for all of it: where Tab scrolls, two rows would each be
    // brought to the same height and look like one.
    let mut h = app_in([SIZE[0], 1400.0], |_| {});
    let stops = stops(&mut h);
    assert!(stops.len() > 30, "{}", stops.len());
    // Once more round: the view scrolls to a stop, so where two of them are
    // to each other shows while the second has the keyboard.
    let place = |h: &H, label: &str| {
        let all = nodes(h);
        let one = all.iter().find(|n| name(n).trim() == label);
        one.expect(label).rect()
    };
    for pair in stops.windows(2) {
        let [(a, _), (b, _)] = pair else { continue };
        press(&mut h, Key::Tab);
        assert_eq!(focused_name(&h).trim(), b);
        let (at, bt) = (place(&h, a), place(&h, b));
        let same_row = (at.center().y - bt.center().y).abs() <= 6.0;
        assert!(
            !same_row || at.left() < bt.left(),
            "{a} at {at:?} comes before {b} at {bt:?}"
        );
    }
}

#[test]
fn an_update_on_offer_comes_before_the_version_and_settings() {
    let mut h = app(|s| s.update = project_transfer::core::UpdateState::Available("9.9.9".into()));
    let stops = stops(&mut h);
    in_order(
        &stops,
        &[
            "Desktop Swift Heron, choose a computer",
            "Update to v9.9.9",
            "Settings",
            "Help",
        ],
    );
}

#[test]
fn screen_readers_meet_a_name_before_the_buttons_beside_it() {
    let h = app(|_| {});
    let all: Vec<String> = nodes(&h).iter().map(name).collect();
    let first = |label: &str| all.iter().position(|n| n == label);
    let (project, pull) = (first("seed-catalog"), first("Pull seed-catalog"));
    assert!(project.is_some() && project < pull, "{project:?} {pull:?}");
    // Its title, a button that renames it, before the buttons beside it.
    let title = all
        .iter()
        .rposition(|n| n == "garden-planner, rename project");
    let delete = first("Delete project");
    assert!(title.is_some() && title < delete, "{title:?} {delete:?}");
}

/// What opens each confirmation the main window has, one control after
/// the other.
const ASKS: [&[&str]; 4] = [
    &["Delete project"],
    &["More for app", "Remove from project"],
    &["Send everything"],
    &["Delete Install git hooks"],
];

#[test]
fn every_confirmation_starts_on_cancel() {
    for ask in ASKS {
        let mut h = app(|_| {});
        for label in ask {
            let first = h.get_all_by_label(label).next();
            first.unwrap_or_else(|| panic!("no {label}")).focus();
            h.run_ok();
            press(&mut h, Key::Enter);
        }
        assert_eq!(dialogs(&h).len(), 1, "{ask:?}");
        assert_eq!(focused_name(&h), "Cancel", "{ask:?}");
    }
}

#[test]
fn a_code_to_confirm_starts_on_cancel() {
    let mut h = app(|s| {
        s.pairing = Some(OutgoingPairView {
            target_name: "Mini Brisk Lynx".into(),
            code: Some("481 205".into()),
            state: PairState::Confirm,
            other_accepted: true,
            answer_by_ms: None,
        })
    });
    assert_eq!(focused_name(&h), "Cancel");
    press(&mut h, Key::Tab);
    assert_eq!(focused_name(&h), "Codes match");
}

#[test]
fn another_computers_request_puts_decline_before_pair() {
    let mut h = app(crate::ui_support::with_pair_prompt);
    let stops = stops(&mut h);
    in_order(&stops, &["Decline", "Pair"]);
}

/// How far the strip at the bottom is from the list above it: the list's
/// edge runs down the whole list, and the strip starts its margin above
/// its button.
fn under_the_list(h: &H) -> f32 {
    let list = h.get_by_label("Project list width").rect().bottom();
    let top = strip(h).top() - 8.0;
    top - list
}

/// The strip's own button, not its list.
fn strip(h: &H) -> Rect {
    h.get_by(|n| n.role() == Role::Button && n.label().is_some_and(|l| l.contains("Activity")))
        .rect()
}

#[test]
fn the_strip_made_last_still_starts_where_the_list_ends() {
    let mut h = app(|s| s.me.list_width = ListWidth::Resizable(240.0));
    assert_eq!(under_the_list(&h), 0.0);
    let closed = strip(&h).top();
    h.get_by_label_contains("Activity").click();
    // In the frame that opens it: no frame shows the strip cut off, or
    // the list running under it.
    h.step();
    let at_once = strip(&h).top();
    assert!(at_once < closed, "{at_once} {closed}");
    assert_eq!(under_the_list(&h), 0.0);
    h.run_ok();
    assert_eq!(strip(&h).top(), at_once);
    assert_eq!(under_the_list(&h), 0.0);
}
