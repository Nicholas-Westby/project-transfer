//! "Find anything": what it finds and where each hit leads. It never
//! starts a transfer or a command itself.

use crate::ui_support::a11y::dialogs;
use crate::ui_support::shots::home::listed;
use crate::ui_support::shots::page_viewer::over_the_page;
use crate::ui_support::{FakeBackend, proposals, ui_harness};
use egui::accesskit::{Role, Toggled};
use egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::transfer::check::Side;
use project_transfer::ui::{App, Sheet};
use std::sync::Arc;

type H = Harness<'static, App>;

fn typed(fake: &Arc<FakeBackend>, text: &str) -> H {
    let mut h = ui_harness(fake.clone());
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run_ok();
    h.get_by_label("What to find").type_text(text);
    h.run_ok();
    h
}

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_ok();
}

#[test]
fn enter_goes_to_the_best_hit_and_the_arrows_to_another() {
    let fake = FakeBackend::seeded();
    let second = project_transfer::ui::Backend::snapshot(&*fake).projects[1].id;
    let mut h = typed(&fake, "tide");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().view.selected, Some(second));
    assert_eq!(h.state().view.sheet, Sheet::None);
    let mut h = typed(&fake, "home");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().view.selected, None);
}

#[test]
fn a_push_or_a_command_opens_its_project_and_runs_nothing() {
    let fake = FakeBackend::seeded();
    for text in ["push garden-planner", "fetch dependencies"] {
        let mut h = typed(&fake, text);
        press(&mut h, Key::Enter);
        assert_eq!(h.state().view.sheet, Sheet::None, "{text}");
        assert!(fake.actions().is_empty(), "{text}: {:?}", fake.actions());
    }
}

#[test]
fn it_reveals_a_folder_and_finds_a_setting_by_another_word() {
    let fake = FakeBackend::seeded();
    let (id, folder) = {
        let s = project_transfer::ui::Backend::snapshot(&*fake);
        (s.projects[0].id, s.projects[0].folders[0].id)
    };
    let mut h = typed(&fake, "app in");
    press(&mut h, Key::Enter);
    assert_eq!(fake.actions(), [Action::RevealFolder(id, folder)]);
    let mut h = typed(&fake, "colour palette");
    press(&mut h, Key::Enter);
    assert!(matches!(h.state().view.sheet, Sheet::Settings(_)));
    assert!(h.query_all_by_label("Theme").next().is_some());
}

/// A folder made on a Mac can spell its accents as letters of their own.
#[test]
fn an_accent_is_found_however_it_is_spelled() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.projects[1].name = "Pla\u{30a}n".into());
    let second = project_transfer::ui::Backend::snapshot(&*fake).projects[1].id;
    let mut h = typed(&fake, "pl\u{e5}n");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().view.selected, Some(second));
}

#[test]
fn nothing_found_says_so_and_enter_stays() {
    let mut h = typed(&FakeBackend::seeded(), "zebra");
    h.get_by_label("Nothing matches “zebra”.");
    press(&mut h, Key::Enter);
    assert!(matches!(h.state().view.sheet, Sheet::Find(_)));
    press(&mut h, Key::Escape);
    assert_eq!(h.state().view.sheet, Sheet::None);
}

/// Left over the list, the pointer chooses nothing: the arrows would leave
/// two rows lit.
#[test]
fn the_pointer_chooses_a_row_by_moving_over_it() {
    let fake = FakeBackend::seeded();
    let mut h = typed(&fake, "garden-planner");
    let first = "garden-planner. Project in Main";
    let chosen = |h: &H| h.get_by_label(first).accesskit_node().toggled() == Some(Toggled::True);
    let at = h.get_by_label(first).rect().center();
    press(&mut h, Key::ArrowDown);
    assert!(!chosen(&h));
    for y in [300.0, 0.0] {
        h.hover_at(at + vec2(0.0, y));
        h.run_ok();
    }
    assert!(chosen(&h), "it moved there");
    press(&mut h, Key::ArrowDown);
    assert!(!chosen(&h), "it rests there");
}

/// The chosen row doesn't pull the list back. The one that comes under the
/// pointer takes over, so that Enter goes to a row in sight.
#[test]
fn the_wheel_can_scroll_the_chosen_row_away() {
    let mut h = ui_harness(FakeBackend::seeded());
    h.set_size(vec2(900.0, 330.0));
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run_ok();
    let home = "Home. How every project stands";
    let before = h.get_by_label(home).rect();
    h.hover_at(before.center());
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, -60.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(30);
    let away = h.get_by_label(home).rect().top();
    assert!(away < before.top() - 30.0, "{away} after {before}");
    let chosen = |h: &H| {
        let rows = h.query_all_by_role(Role::Button);
        let lit = |n: &egui_kittest::Node| n.accesskit_node().toggled() == Some(Toggled::True);
        let mut rows = rows.filter(|n| lit(n) && n.rect().contains(before.center()));
        rows.next().and_then(|n| n.accesskit_node().label())
    };
    let under = chosen(&h).expect("the row under the pointer");
    assert_ne!(under, home);
    // The arrows go on from there, with the pointer where it was.
    press(&mut h, Key::ArrowDown);
    assert_eq!(chosen(&h), None);
    press(&mut h, Key::ArrowUp);
    assert_eq!(chosen(&h), Some(under));
}

/// Something that asks first keeps the keys, and so does what another
/// computer or the page under it opened.
#[test]
fn its_keys_do_nothing_over_another_sheet() {
    let named = |h: &H| -> Vec<_> {
        let all = dialogs(h);
        all.iter().map(|d| d.accesskit_node().label()).collect()
    };
    let settings = |h: &mut H| h.get_by_label("Settings").click();
    let none = |_: &mut H| {};
    let file = listed(0);
    over_the_page(&file, "src/beds/layout.rs", Some(Side::Here));
    let proposal = FakeBackend::seeded();
    proposal.update(proposals::new_one);
    let sheets: [(_, fn(&mut H)); 3] = [
        (FakeBackend::seeded(), settings),
        (file, none),
        (proposal, none),
    ];
    for (fake, open) in sheets {
        let mut h = ui_harness(fake);
        open(&mut h);
        h.run_ok();
        let sheet = named(&h);
        assert_eq!(sheet.len(), 1, "{sheet:?}");
        h.key_press_modifiers(Modifiers::COMMAND, Key::K);
        h.run_ok();
        assert_eq!(named(&h), sheet);
    }
}
