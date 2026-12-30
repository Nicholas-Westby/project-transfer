//! Large text in a small window: a sheet's lines fit the window, so that
//! nobody has to scroll each of them sideways to read it (WCAG 1.4.10). The
//! project's page may be wider: its folders are a table of two computers.

use super::small_windows::{H, SMALLEST_ZOOMED, shown};
use super::small_windows_screens::{self, Screen, at, none};
use super::small_windows_sheets;
use crate::ui_support::a11y::{inside, level_bars, name};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

const fn tab(name: &'static str, open: &'static [&'static str]) -> Screen {
    Screen {
        name,
        set: none,
        open,
    }
}

/// What the other tests of small windows don't open.
const MORE: &[Screen] = &[
    tab("ignore list", &["Settings", "Ignore list"]),
    tab("advanced settings", &["Settings", "Advanced"]),
    tab("built-in commands", &["Add command", "Built-in commands"]),
    tab("new chain", &["Add command", "Chain"]),
];

/// What of the sheet on top is wider than it, and the bars that scroll a
/// part of it sideways. A field of one line cuts its text.
fn too_wide(h: &H, screen: &str) -> Vec<String> {
    let sheet = h.ctx.memory(|m| m.area_rect(m.top_modal_layer()?.id));
    let Some(edge) = sheet.map(|r| r.right()) else {
        return Vec::new();
    };
    let wide = shown(h)
        .into_iter()
        .filter(|(at, n)| at.right() > edge && !inside(n, Role::TextInput));
    let wide = wide.map(|(at, n)| format!("{} at {at:?}", name(&n)));
    let bars = level_bars(h)
        .into_iter()
        .map(|at| format!("a bar at {at:?}"));
    let found = wide.chain(bars);
    found.map(|what| format!("{screen}: {what}")).collect()
}

/// A computer's name can be long, and the page beside the list has less than
/// half of such a window.
#[test]
fn a_project_page_with_changed_files_fits_the_smallest_window_zoomed() {
    let fake = crate::ui_support::shots::home::listed(0);
    fake.update(|s| {
        for p in &mut s.peers {
            p.peer.name = "Nicole's old laptop in the workshop".into();
        }
    });
    // The table of folders is wider, and with it the line under it.
    let table = |n: &str| n.starts_with("More for ") || n.starts_with("Last pushed");
    for height in [480.0, 300.0] {
        let mut h = crate::ui_support::ui_harness(fake.clone());
        h.set_size([450.0, height].into());
        h.run_ok();
        let wide = shown(&h)
            .into_iter()
            .filter(|(at, n)| at.right() > 450.5 && !table(&name(n)));
        let wide: Vec<_> = wide
            .map(|(at, n)| format!("{} at {at:?}", name(&n)))
            .collect();
        assert!(wide.is_empty(), "{height}:\n{}", wide.join("\n"));
    }
}

/// Home, Find and Inbox leave room for one below them.
#[test]
fn a_project_shows_in_the_list_of_the_smallest_window_zoomed() {
    let mut h = crate::ui_support::ui_harness(crate::ui_support::FakeBackend::seeded());
    h.set_size(SMALLEST_ZOOMED.into());
    h.run_ok();
    let add = h.get_by_label("New project").rect();
    let row = h
        .get_all_by_label_contains("garden-planner")
        .next()
        .unwrap();
    assert!(row.rect().bottom() <= add.top(), "{:?} {add:?}", row.rect());
}

/// Side by side with a long path its title would have no room. Found by the
/// path, as each system has words of its own for showing a folder.
#[test]
fn what_is_found_shows_its_title_in_one_line_over_a_long_path() {
    let fake = crate::ui_support::FakeBackend::seeded();
    fake.update(|s| {
        for f in &mut s.projects[0].folders {
            f.local_path = Some(
                "C:/Users/somebody/Documents/everything for the garden/plans/this year".into(),
            );
        }
    });
    let mut h = crate::ui_support::ui_harness(fake);
    h.set_size(SMALLEST_ZOOMED.into());
    h.run_ok();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run_ok();
    assert_eq!(too_wide(&h, "find"), Vec::<String>::new());
    h.get_by_label("What to find").type_text("everything");
    h.run_ok();
    assert_eq!(too_wide(&h, "find"), Vec::<String>::new());
    let hits = shown(&h)
        .into_iter()
        .filter(|(_, n)| name(n).contains("everything for"));
    let high: Vec<f32> = hits.map(|(at, _)| at.height()).collect();
    assert!(
        !high.is_empty() && high.iter().all(|h| *h < 100.0),
        "{high:?}"
    );
}

#[test]
fn no_line_of_a_sheet_is_wider_than_the_smallest_window_zoomed() {
    let lists = [
        small_windows_screens::SCREENS,
        small_windows_sheets::SCREENS,
        MORE,
    ];
    let every = lists.into_iter().flatten();
    let wide: Vec<_> = every
        .flat_map(|s| too_wide(&at(s, SMALLEST_ZOOMED), s.name))
        .collect();
    assert!(
        wide.is_empty(),
        "{} too wide:\n{}",
        wide.len(),
        wide.join("\n")
    );
}
