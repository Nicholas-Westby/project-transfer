//! Page Up, Page Down, Home and End in an area of controls that scrolls,
//! as Help says: they move the keyboard by what shows, or to either end,
//! and the area follows. Text longer than what shows is read first.

use crate::ui_support::a11y::{focused, focused_name};
use crate::ui_support::drawn::painted;
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build, chains, proposals};
use egui::accesskit::Role;
use egui::{Key, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::ui::App;
use std::collections::BTreeSet;
use uuid::Uuid;

type H = Harness<'static, App>;

/// The seed with 30 more projects, project-0 to project-29.
fn many() -> H {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let first = s.projects[0].clone();
        for n in 0..30 {
            let mut p = first.clone();
            p.id = Uuid::from_u128(1000 + n);
            p.name = format!("project-{n}");
            s.projects.push(p);
        }
    });
    let mut h = build(fake, Box::new(NoPicker), SIZE, 1.0, false);
    h.run_ok();
    h
}

fn key(h: &mut H, k: Key) {
    h.key_press(k);
    // The area follows the keyboard over the next passes.
    for _ in 0..3 {
        h.run_ok();
    }
}

fn window(h: &H) -> Rect {
    Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(SIZE[0], SIZE[1]))
        .intersect(h.ctx.content_rect())
}

/// The control with the keyboard is in sight.
fn shows(h: &H) -> bool {
    let r = focused(h).expect("a control has the keyboard").rect();
    window(h).contains_rect(r)
}

fn number(name: &str) -> usize {
    name.trim_start_matches("project-").parse().unwrap_or(0)
}

#[test]
fn page_keys_home_and_end_move_through_the_project_list() {
    let mut h = many();
    h.get_by_role_and_label(Role::Button, "project-0").focus();
    h.run_ok();
    key(&mut h, Key::PageDown);
    let after = focused_name(&h);
    assert!(
        after.starts_with("project-") && number(&after) > 3,
        "{after}"
    );
    assert!(shows(&h), "{after} is in sight");
    key(&mut h, Key::PageUp);
    assert!(
        number(&focused_name(&h)) < number(&after),
        "{}",
        focused_name(&h)
    );
    // The last control in the list: Pull, on the project only the other
    // computer has.
    key(&mut h, Key::End);
    assert_eq!(focused_name(&h), "Pull seed-catalog");
    assert!(shows(&h));
    key(&mut h, Key::Home);
    assert_eq!(focused_name(&h), "garden-planner");
    assert!(shows(&h));
}

#[test]
fn end_and_home_reach_the_ends_of_settings() {
    let mut h = build(
        FakeBackend::seeded(),
        Box::new(NoPicker),
        [900.0, 600.0],
        1.0,
        false,
    );
    h.run_ok();
    h.get_by_role_and_label(Role::Button, "Settings").focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    h.run_ok();
    // In a field, Home and End move in its text: from a button.
    let first = "Keep files that transfers replace or delete here";
    h.get_by_label("Advanced").click_accesskit();
    h.run_ok();
    h.get_by_role_and_label(Role::Button, "Add a type").focus();
    h.run_ok();
    key(&mut h, Key::End);
    let last = focused_name(&h);
    assert!(!["Add a type", ""].contains(&last.as_str()), "{last}");
    assert!(shows(&h), "{last} is in sight");
    key(&mut h, Key::Home);
    assert_eq!(focused_name(&h), first);
    assert!(shows(&h));
}

const LINES: usize = 200;

/// `echo 1` and on.
fn script() -> String {
    let each: Vec<String> = (1..=LINES).map(|n| format!("echo {n}")).collect();
    each.join("\n")
}

/// The lines of `script` in sight, by their numbers.
fn lines(h: &H) -> Vec<usize> {
    let texts = painted(h).into_iter();
    texts
        .filter_map(|(t, _)| t.strip_prefix("echo ")?.parse().ok())
        .collect()
}

/// What was proposed could be accepted by keyboard without a way to read
/// more of it than its first and last page.
#[test]
fn a_long_text_is_read_to_its_end_before_the_keyboard_goes_on() {
    let fake = FakeBackend::seeded();
    fake.update(|s| proposals::new_text(s, &script()));
    let mut h = build(fake, Box::new(NoPicker), SIZE, 1.0, false);
    h.run_ok();
    key(&mut h, Key::Tab);
    let heading = "New command: Build in garden-planner";
    assert_eq!(focused_name(&h), heading);
    let mut seen: BTreeSet<usize> = lines(&h).into_iter().collect();
    for _ in 0..40 {
        if focused_name(&h) != heading {
            break;
        }
        key(&mut h, Key::PageDown);
        seen.extend(lines(&h));
    }
    let missed: Vec<usize> = (1..=LINES).filter(|n| !seen.contains(n)).collect();
    assert!(missed.is_empty(), "never in sight: {missed:?}");
    assert_ne!(focused_name(&h), heading, "it goes on in the end");
    assert!(shows(&h));
    // And back up to the first line, by way of the lines between.
    let mut back: BTreeSet<usize> = lines(&h).into_iter().collect();
    for _ in 0..40 {
        key(&mut h, Key::PageUp);
        back.extend(lines(&h));
    }
    assert_eq!(back.len(), LINES);
    assert_eq!(focused_name(&h), heading);
}

/// A chain that asks for nothing shows its scripts and no control, and
/// the keyboard is on the button beside the one that runs them all.
#[test]
fn a_sheet_of_text_is_read_from_its_buttons() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        chains::with_plain(s);
        for c in s.projects[0].commands.iter_mut().skip(1) {
            c.line = script();
        }
    });
    let mut h = build(fake, Box::new(NoPicker), SIZE, 1.0, false);
    h.run_ok();
    h.get_by_label("Run Prepare workspace").click_accesskit();
    for _ in 0..3 {
        h.run_ok();
    }
    assert_eq!(focused_name(&h), "Cancel");
    let cancel = h.get_by_label("Cancel").rect().top();
    let last = |h: &H| {
        let all = h.get_all_by_label_contains("echo 200");
        all.last().unwrap().rect()
    };
    let start = last(&h);
    assert!(start.bottom() > cancel, "all of it shows as it is");
    for _ in 0..40 {
        let was = last(&h).top();
        key(&mut h, Key::PageDown);
        assert!(was - last(&h).top() < cancel, "it skipped some");
    }
    assert!(last(&h).bottom() < cancel);
    assert_eq!(focused_name(&h), "Cancel");
    key(&mut h, Key::Home);
    assert_eq!(last(&h), start);
}
