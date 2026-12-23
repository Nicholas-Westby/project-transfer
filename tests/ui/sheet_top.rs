//! A sheet opens at its top, however far it was scrolled when it closed.
//! One that only gave way to another comes back as it was (`sheet_stack`).

use crate::ui_support::a11y::{dialogs, in_dialog, name, nodes};
use crate::ui_support::remote::{self, DESKTOP, TOKEN};
use crate::ui_support::viewer::wheel;
use crate::ui_support::{FakeBackend, NoPicker, build};
use egui::{Key, Rect, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Outcome, PastRun};
use project_transfer::model::groups::Row;
use project_transfer::ui::App;

type H = Harness<'static, App>;

/// All that the sheet `title` has, and where.
fn has(h: &H, title: &str) -> Vec<(String, Rect)> {
    let all = nodes(h).into_iter().filter(|n| in_dialog(n, title));
    let placed = all.filter(|n| n.accesskit_node().bounding_box().is_some());
    placed.map(|n| (name(&n), n.rect())).collect()
}

fn open(h: &mut H, opener: &str) {
    h.get_by_label(opener).click_accesskit();
    h.run_ok();
}

#[test]
fn a_sheet_closed_while_scrolled_down_opens_at_its_top() {
    for title in ["Add command", "Help", "Settings"] {
        // Too short for any of them.
        let size = [733.0, 480.0];
        let mut h = build(FakeBackend::seeded(), Box::new(NoPicker), size, 1.0, false);
        h.run_ok();
        open(&mut h, title);
        let at_first = has(&h, title);
        wheel(&mut h, pos2(366.0, 240.0), 0.0, -400.0);
        assert_ne!(has(&h, title), at_first, "{title} scrolls");
        h.key_press(Key::Escape);
        h.run_ok();
        assert!(dialogs(&h).is_empty(), "{title}");
        open(&mut h, title);
        assert_eq!(has(&h, title), at_first, "{title}");
    }
}

/// It didn't give way to the one under it, which only comes back.
#[test]
fn a_sheet_opened_from_another_opens_at_its_top_again_too() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        remote::offered(s, "./token");
        for _ in 0..12 {
            let row = Row::There(DESKTOP, TOKEN);
            let run = PastRun::new(s.projects[0].id, row, "You".into());
            let id = run.id;
            s.history.start(run);
            s.history.finish(id, Outcome::Exited(0));
        }
    });
    // Wide enough for the link to the list.
    let mut h = build(fake, Box::new(NoPicker), [1100.0, 480.0], 1.0, false);
    h.run_ok();
    open(&mut h, "2 remote commands");
    let list = name(&dialogs(&h)[0]);
    let history = "History of API token on Desktop Swift Heron in garden-planner";
    open(&mut h, history);
    let title = name(&dialogs(&h)[0]);
    assert_ne!(title, list);
    let at_first = has(&h, &title);
    wheel(&mut h, pos2(550.0, 240.0), 0.0, -400.0);
    assert_ne!(has(&h, &title), at_first, "{title} scrolls");
    h.key_press(Key::Escape);
    h.run_ok();
    assert_eq!(name(&dialogs(&h)[0]), list);
    open(&mut h, history);
    assert_eq!(has(&h, &title), at_first);
}
