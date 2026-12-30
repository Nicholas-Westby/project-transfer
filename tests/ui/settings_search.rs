//! The search in Settings: what it finds on any of the tabs shows and works
//! as it does there, and the keyboard goes where a search field sends it.

use super::chains::{click, enter};
use super::proposals_race::timed;
use crate::ui_support::a11y::{dialogs, focused_name, name, nodes, takes_focus};
use crate::ui_support::viewer::wheel;
use crate::ui_support::{FakeBackend, NoPicker, build, ui_harness};
use egui::accesskit::{Live, Role, Toggled};
use egui::{Key, Modifiers, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, UpdateState};
use project_transfer::ignore_rules::Conditional;
use project_transfer::input_types::{CustomType, InputTypeId};
use project_transfer::ui::App;
use std::collections::BTreeSet;
use std::sync::Arc;

type H = Harness<'static, App>;

const SEARCH: &str = "Search settings";
const TABS: [&str; 3] = ["General", "Ignore list", "Advanced"];

fn opened(fake: &Arc<FakeBackend>, size: [f32; 2]) -> H {
    let mut h = build(fake.clone(), Box::new(NoPicker), size, 1.0, false);
    h.state_mut().view.program = Some("/opt/project-transfer".into());
    h.run_ok();
    click(&mut h, "Settings");
    h
}

fn settings() -> H {
    let mut h = ui_harness(FakeBackend::seeded());
    click(&mut h, "Settings");
    h
}

fn has(h: &H, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

fn typed(h: &H) -> String {
    let field = h.get_by_role_and_label(Role::TextInput, SEARCH);
    field.accesskit_node().value().unwrap_or_default()
}

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_ok();
}

#[test]
fn a_search_shows_what_it_finds_on_every_tab_and_nothing_else() {
    let mut h = settings();
    enter(&mut h, SEARCH, "voice");
    for shown in [
        "1 match in General",
        "Let paired computers send notifications",
        "1 match in Advanced",
        "Show tours",
    ] {
        assert!(has(&h, shown), "{shown}");
    }
    for other in ["Name of this computer", "Mute all sounds", "Your patterns"] {
        assert!(!has(&h, other), "{other}");
    }
    // Of a heading over several settings, only those that were found.
    enter(&mut h, SEARCH, "font size");
    assert!(has(&h, "Appearance") && has(&h, "150%"));
    assert!(!has(&h, "Chalkboard") && !has(&h, "Fit content"));
    enter(&mut h, SEARCH, "printer");
    let none = "No matching settings. Try another word or clear the search.";
    let none = h.get_by_label(none);
    assert_eq!(none.accesskit_node().live(), Live::Polite);
    assert!(
        TABS.iter()
            .all(|tab| !has(&h, &format!("1 match in {tab}")))
    );
}

/// Of the sheet, what the keyboard can work, by name.
fn controls(h: &H) -> BTreeSet<String> {
    let sheet = dialogs(h).pop().expect("Settings");
    let sheet = sheet.accesskit_node();
    let inside = |n: &egui_kittest::Node<'_>| n.accesskit_node().is_descendant_of(&sheet);
    let all = nodes(h).into_iter().filter(|n| takes_focus(n) && inside(n));
    all.map(|n| name(&n)).collect()
}

/// A setting that is missing from the words the search goes by would be
/// there on its tab and never be found. The tour is no setting, and nobody
/// looks for an update by its number.
#[test]
fn every_control_on_the_tabs_is_found_by_its_name() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.update = UpdateState::Available("9.8.7".into());
        s.me.extra_ignores = vec!["*.blend1".into()];
        s.me.conditional_ignores = vec![Conditional::new("*.map", "package.json")];
        s.me.always_include = vec![".envrc".into()];
        s.me.input_types = vec![CustomType {
            id: InputTypeId::from_u128(7),
            name: "Ticket number".into(),
            pattern: "[A-Z]{2}-[0-9]{4}".into(),
            ignore_case: false,
            several_lines: false,
            allow_empty: false,
            valid: Vec::new(),
            invalid: Vec::new(),
        }];
    });
    let mut h = opened(&fake, [1100.0, 720.0]);
    enter(&mut h, SEARCH, "printer");
    let always = controls(&h);
    let mut lost = Vec::new();
    let mut seen = 0;
    for tab in TABS {
        click(&mut h, tab);
        let no_setting = |c: &&String| c.starts_with("Tour ") || c.starts_with("Update to ");
        for control in controls(&h).difference(&always).filter(|c| !no_setting(c)) {
            seen += 1;
            enter(&mut h, SEARCH, control);
            if !controls(&h).contains(control) {
                lost.push(format!("{control} in {tab}"));
            }
        }
    }
    assert!(seen > 70, "only {seen} controls");
    assert!(lost.is_empty(), "not found:\n{}", lost.join("\n"));
}

#[test]
fn a_tab_ends_the_search_and_shows_all_it_has() {
    let mut h = settings();
    let chosen = |h: &H| -> Vec<&str> {
        let on = |tab: &&str| {
            let tab = h.get_by_role_and_label(Role::Button, tab);
            tab.accesskit_node().toggled() == Some(Toggled::True)
        };
        TABS.into_iter().filter(on).collect()
    };
    assert_eq!(chosen(&h), ["General"]);
    enter(&mut h, SEARCH, "mute");
    assert!(chosen(&h).is_empty(), "what shows is no tab's");
    click(&mut h, "Advanced");
    assert_eq!((typed(&h).as_str(), chosen(&h)), ("", vec!["Advanced"]));
    assert!(has(&h, "Open log folder") && has(&h, "Add a type"));
}

#[test]
fn escape_clears_the_search_and_then_closes_settings() {
    let mut h = settings();
    click(&mut h, "Ignore list");
    enter(&mut h, SEARCH, "mute");
    press(&mut h, Key::Escape);
    assert_eq!(
        (typed(&h), focused_name(&h)),
        (String::new(), SEARCH.into())
    );
    assert!(has(&h, "Your patterns"), "the tab from before");
    enter(&mut h, SEARCH, "mute");
    click(&mut h, "Clear search settings");
    assert!(has(&h, "Your patterns"));
    press(&mut h, Key::Escape);
    assert!(dialogs(&h).is_empty());
}

#[test]
fn the_shortcut_reaches_the_search_of_the_sheet_and_not_the_one_under_it() {
    let mut h = settings();
    h.get_by_label("Cancel").focus();
    h.run_ok();
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_ok();
    assert_eq!(focused_name(&h), SEARCH);
}

/// Beside the title the search comes first, where it would take the page
/// keys from what they scroll.
#[test]
fn the_keyboard_starts_on_the_tab_that_shows_wherever_the_search_is() {
    for (size, first) in [([1100.0, 720.0], "General"), ([450.0, 300.0], SEARCH)] {
        let mut h = opened(&FakeBackend::seeded(), size);
        let top = |h: &H| h.get_by_label("This computer").rect().top();
        let unscrolled = top(&h);
        press(&mut h, Key::PageDown);
        assert!(top(&h) < unscrolled, "{size:?}: it scrolls");
        assert_eq!(focused_name(&h), "General", "{size:?}");
        h.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
        h.run_ok();
        let before = focused_name(&h);
        assert_eq!(before == SEARCH, first == SEARCH, "{size:?}: {before}");
    }
}

/// Without the second press of two quick ones: what it goes to may act.
#[test]
fn enter_goes_to_the_first_control_found_and_presses_nothing() {
    let fake = FakeBackend::seeded();
    let mut h = timed(&fake);
    h.run_steps(6);
    click(&mut h, "Settings");
    let enter_key = |h: &mut H| {
        h.key_press(Key::Enter);
        h.run_steps(2);
    };
    // With nothing typed there is nothing to go to, now or once there is.
    h.get_by_role_and_label(Role::TextInput, SEARCH).focus();
    h.run_steps(2);
    enter_key(&mut h);
    assert_eq!(focused_name(&h), SEARCH);
    h.get_by_role_and_label(Role::TextInput, SEARCH)
        .type_text("debug");
    h.run_steps(2);
    assert_eq!(
        (typed(&h).as_str(), focused_name(&h)),
        ("debug", SEARCH.into())
    );
    enter_key(&mut h);
    enter_key(&mut h);
    assert_eq!(focused_name(&h), "Open log folder");
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    h.run_steps(12);
    enter_key(&mut h);
    assert_eq!(fake.actions(), [Action::OpenLogFolder]);
}

#[test]
fn what_a_search_found_is_changed_and_saved_there() {
    let fake = FakeBackend::seeded();
    let mut h = opened(&fake, [1100.0, 720.0]);
    enter(&mut h, SEARCH, "silence");
    click(&mut h, "Mute all sounds");
    enter(&mut h, SEARCH, "zoom");
    click(&mut h, "150%");
    click(&mut h, "General");
    let muted = h.get_by_role_and_label(Role::CheckBox, "Mute all sounds");
    assert_eq!(muted.accesskit_node().toggled(), Some(Toggled::True));
    click(&mut h, "Save settings");
    let size = project_transfer::model::TextSize(150);
    let sent = [Action::SetTextSize(size), Action::SetSounds(false)];
    assert_eq!(fake.actions(), sent);
}

/// The button that saves is off, and what it waits for may not have been
/// found.
#[test]
fn a_field_that_holds_up_saving_is_named_unless_it_shows() {
    const ELSEWHERE: &str = "Check the highlighted fields in Advanced.";
    let mut h = settings();
    click(&mut h, "Advanced");
    enter(&mut h, "Timeout in minutes", "99");
    enter(&mut h, SEARCH, "mute");
    assert!(has(&h, ELSEWHERE));
    enter(&mut h, SEARCH, "deadline");
    assert!(!has(&h, ELSEWHERE));
    assert!(has(&h, "Enter a whole number from 1 to 60 minutes."));
    let save = h.get_by_label("Save settings");
    assert!(save.accesskit_node().is_disabled());
}

/// Where the line is that says how many were found on General.
fn in_general(h: &H) -> f32 {
    let all = nodes(h).into_iter();
    let mut lines = all.filter(|n| name(n).ends_with(" in General"));
    lines.next().expect("something in General").rect().top()
}

/// In windows with room for the field beside the tabs and without.
#[test]
fn the_first_letter_moves_neither_the_field_nor_what_is_under_it() {
    for size in [[1100.0, 720.0], [550.0, 360.0], [450.0, 300.0]] {
        let mut h = opened(&FakeBackend::seeded(), size);
        let at = |h: &H, name: &str| h.get_by_label(name).rect();
        let field = at(&h, SEARCH);
        let under = at(&h, "This computer").top();
        // The heading is also that of the first setting this finds.
        enter(&mut h, SEARCH, "g");
        assert_eq!(at(&h, SEARCH), field, "{size:?}");
        let clear = at(&h, "Clear search settings");
        assert!(clear.y_range().contains(field.center().y), "{size:?}");
        let first = in_general(&h);
        assert!((first - under).abs() < 4.0, "{size:?}: {first} and {under}");
    }
}

#[test]
fn what_is_found_next_shows_from_its_top() {
    let mut h = opened(&FakeBackend::seeded(), [733.0, 480.0]);
    enter(&mut h, SEARCH, "general");
    let first = in_general(&h);
    wheel(&mut h, pos2(366.0, 300.0), 0.0, -300.0);
    assert!(in_general(&h) < first, "it scrolls");
    enter(&mut h, SEARCH, "paired");
    assert_eq!(in_general(&h), first);
}
