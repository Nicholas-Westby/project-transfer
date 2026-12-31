//! The proofs of what is said of Settings.

use super::cores::{Other, both, checks, read, transfer, two, write};
use super::desk::Desk;
use crate::core_support::start;
use egui_kittest::kittest::NodeT;
use project_transfer::core::Action;
use project_transfer::model::project_groups::GroupEdit;
use project_transfer::model::{Direction, TextSize, ThemeChoice};
use project_transfer::transfer::projects::now_ms;
use project_transfer::ui::Sheet;

/// The tabs, each with a setting that is on it.
const TABS: [(&str, &str); 3] = [
    ("General", "Name of this computer"),
    ("Ignore list", "New pattern"),
    ("Advanced", "Timeout in minutes"),
];

fn settings() -> Desk {
    let mut d = Desk::alone();
    d.press("Settings");
    d
}

/// Which of those settings can be changed now.
fn there(d: &Desk) -> Vec<&'static str> {
    let shows = |n: &str| d.on(|name| name == n).is_some();
    TABS.iter().map(|t| t.1).filter(|n| shows(n)).collect()
}

pub fn settings_are_on_three_tabs() {
    let mut d = settings();
    for (tab, setting) in TABS {
        d.press(tab);
        assert_eq!(there(&d), [setting], "{tab}");
    }
}

pub fn settings_search_covers_all() {
    let mut d = settings();
    for (tab, _) in TABS {
        d.press(tab);
        for (_, setting) in TABS {
            d.enter("Search settings", setting);
            assert!(there(&d).contains(&setting), "{setting} from {tab}");
            // What was found is the setting itself.
            let found = d.control(|n| n == setting).unwrap();
            assert!(found.accesskit_node().is_text_input());
        }
    }
}

/// Shed sends the project in its folder `from`, which this computer doesn't
/// have yet. Returns whether it came to `to`.
fn arrives(d: &Desk, there: &Other, from: &str, to: &str) -> bool {
    write(&there.dir, &format!("{from}/list.txt"), "one");
    there.core.act(Action::CreateProject {
        name: from.into(),
        folder: from
            .split('/')
            .fold(there.dir.path().into(), |at, part| at.join(part)),
    });
    there.core.settle();
    let new = there.core.state().projects.last().unwrap().id;
    transfer(&there.core, d.id(), new, Direction::Push);
    read(&d.dir, &format!("{to}/list.txt")).as_deref() == Some("one")
}

pub fn arrivals_go_to_projects_folder() {
    let (mut d, there) = two();
    d.press("Settings");
    let folder = d.state().me.projects_folder.clone();
    assert_eq!(folder, d.path().join("Dev"));
    let shown = d.under("Projects folder");
    let end = format!("{}Dev", std::path::MAIN_SEPARATOR);
    assert!(shown.ends_with(&end), "{shown}");
    // From any other disk or folder, and from the Projects folder there.
    assert!(arrives(&d, &there, "src/Orchard", "Dev/Orchard"));
    assert!(arrives(&d, &there, "Dev/Herbs", "Dev/Herbs"));
    // From elsewhere under the home there: tools look for some of those at
    // one place under home.
    assert!(arrives(
        &d,
        &there,
        "user/Documents/Beds",
        "user/Documents/Beds"
    ));
}

pub fn projects_folder_changes() {
    let (mut d, there) = two();
    d.press("Settings");
    d.pick("work/Shared");
    d.press("Choose folder");
    d.press("Save settings");
    assert!(arrives(&d, &there, "src/Orchard", "work/Shared/Orchard"));
    assert_eq!(read(&d.dir, "Dev/Orchard/list.txt"), None);
}

pub fn theme_and_text_size_are_chosen() {
    let mut d = settings();
    for theme in [ThemeChoice::Light, ThemeChoice::Blueprint] {
        d.press(theme.name());
        assert_eq!(d.state().me.theme, theme);
    }
    d.press("150%");
    assert_eq!(d.state().me.text_size, TextSize(150));
    // Both are there after a new start.
    let dir = d.quit();
    let d = Desk::over(start(dir.path()), dir);
    let me = d.state().me.clone();
    let kept = (me.theme, me.text_size);
    assert_eq!(kept, (ThemeChoice::Blueprint, TextSize(150)));
}

pub fn look_shows_at_once() {
    let mut d = settings();
    let ground = |d: &Desk| d.h.ctx.global_style().visuals.panel_fill;
    let tall = |d: &Desk| d.h.ctx.pixels_per_point();
    let (dark, usual) = (ground(&d), tall(&d));
    d.press(ThemeChoice::Light.name());
    let light = ground(&d);
    assert!(light.r() > dark.r() + 60, "{dark:?} to {light:?}");
    d.press("150%");
    assert!((tall(&d) / usual - 1.5).abs() < 0.01);
    // Settings is still open, and nothing was saved.
    assert!(matches!(d.h.state().view.sheet, Sheet::Settings(_)));
}

pub fn shown_projects_are_checked() {
    let (mut d, there) = two();
    let files = [("list.txt", "one")];
    let [garden, herbs] = ["Garden", "Herbs"].map(|n| d.shared(n, &files, &there));
    let later = uuid::Uuid::new_v4();
    d.act(Action::GroupProjects(GroupEdit::Create {
        id: later,
        name: "Later".into(),
        into: None,
        projects: vec![herbs],
    }));
    d.press("Settings");
    d.press("Check projects for changes");
    d.press("Save settings");
    let checked = |d: &Desk| {
        let s = d.state();
        let done = s.changes.checking.is_none();
        let has = |p| s.changes.checked.contains_key(&p);
        done.then(|| [garden, herbs].map(has))
    };
    d.until("the check", |d| checked(d) == Some([true, false]));
    // The list shows the other group: now that one is looked at.
    d.act(Action::GroupProjects(GroupEdit::Show(Some(later))));
    d.until("the other check", |d| checked(d).is_some_and(|c| c[1]));
}

pub fn checks_come_as_often_as_set() {
    let (mut d, _there, garden) = both(&[("list.txt", "one")]);
    d.act(checks(true, 15));
    d.until("the first check", |d| {
        d.state().changes.checked.contains_key(&garden)
    });
    // What the core goes by, and the project's page tells: the clock itself
    // is `watch_plan`'s, whose tests set it.
    for (label, minutes) in [("5 min", 5), ("1 hour", 60)] {
        d.press("Settings");
        d.press(label);
        d.press("Save settings");
        let last = |d: &Desk| d.state().changes.checked[&garden].at_ms;
        d.until("the next time", |d| {
            let next = d.state().changes.next_ms;
            let after = next.map(|next| (next - last(d)) as f64 / 60_000.0);
            after.is_some_and(|m| (m - f64::from(minutes)).abs() < 0.9)
        });
        let left = d.state().changes.next_ms.unwrap() - now_ms();
        let left = (left as f64 / 60_000.0).ceil();
        let says = |m: f64| format!("next check in {m:.0} min");
        assert!(d.says(&says(left)) || d.says(&says(left - 1.0)) || d.says("next check in 1 hour"));
    }
}

pub fn save_keeps_changes() {
    let mut d = settings();
    d.enter("Name of this computer", "Bench");
    d.press("30 min");
    d.press("Advanced");
    d.press("Show tours");
    d.press("Save settings");
    assert!(matches!(d.h.state().view.sheet, Sheet::None));
    let dir = d.quit();
    let d = Desk::over(start(dir.path()), dir);
    let me = d.state().me.clone();
    let kept = (me.name.as_str(), me.watch.every_min, me.hide_tours);
    assert_eq!(kept, ("Bench", 30, true));
}

pub fn cancel_drops_changes() {
    let mut d = settings();
    let before = d.state().me.clone();
    d.enter("Name of this computer", "Bench");
    d.press("30 min");
    d.press("Ignore list");
    d.enter("New pattern", "*.scratch");
    d.press("Add pattern");
    d.press("Cancel");
    assert!(matches!(d.h.state().view.sheet, Sheet::None));
    d.core.settle();
    assert_eq!(d.state().me, before);
    // Settings opens with what holds.
    d.press("Settings");
    assert_eq!(d.value("Name of this computer"), Some(before.name));
}
