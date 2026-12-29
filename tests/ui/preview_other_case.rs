//! A preview that adds a file over one the other computer has in other case or
//! spelled another way. Listed as added, it looks as if it took nothing's
//! place.

use crate::ui_support::batch::push_batch;
use crate::ui_support::preview::{button, in_other_case, in_other_spelling, open, preview};
use crate::ui_support::seed::file;
use crate::ui_support::{FakeBackend, sample_preview, ui_harness};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{TransferState, UiState};
use project_transfer::manifest::Change;
use project_transfer::model::Direction;
use project_transfer::transfer::Preview;
use project_transfer::viewer::Copies;
use std::sync::Arc;

const REPLACES: &str = "docs/Beds.md (replaces beds.md)";

#[test]
fn a_new_name_says_which_file_it_replaces_and_shows_the_two() {
    let (fake, mut h) = preview(in_other_case);
    h.get_by_label(
        "1 added file replaces one on Desktop Swift Heron whose name differs only by case. Check \
         before you continue.",
    );
    h.get_by_label(
        "2 files newer on Desktop Swift Heron are unticked, so they stay as they are. Tick them \
         to include them anyway.",
    );
    // In sight without opening a list, as is all that can lose work.
    h.get_by_label("docs/Soil.md (replaces soil.md, newer on Desktop Swift Heron), in app");
    h.get_by_label(&format!("{REPLACES}, in app"));
    button(&h, "Open docs/Beds.md in app").click();
    h.run();
    assert_eq!(fake.actions(), vec![open("docs/Beds.md", Copies::Both)]);
}

/// On a Mac, where the old name can look just like the new one.
#[test]
fn a_name_spelled_another_way_is_one_line_that_says_so() {
    let (fake, mut h) = preview(in_other_spelling);
    h.get_by_label(
        "1 added file replaces one on Desktop Swift Heron whose name is spelled another way. \
         Check before you continue.",
    );
    h.get_by_label("docs/Fusswege.md (replaces Fu\u{df}wege.md), in app");
    let cafe = "docs/Caf\u{e9}.md";
    let says = "replaces one whose accents are stored another way, newer on Desktop Swift Heron";
    h.get_by_role_and_label(Role::CheckBox, &format!("{cafe} ({says}), in app"));
    button(&h, &format!("Open {cafe} in app")).click();
    h.run();
    assert_eq!(fake.actions(), vec![open(cafe, Copies::Both)]);
}

#[test]
fn a_pull_says_it_of_this_computer_and_only_of_what_goes() {
    let (_, h) = preview(|p| {
        in_other_case(p);
        p.request.direction = Direction::Pull;
    });
    h.get_by_label(
        "1 added file replaces one on this computer whose name differs only by case. Check before \
         you continue.",
    );
    // Left as it is, or known to be the other computer's own from before.
    for quiet in [true, false] {
        let (_, h) = preview(|p| {
            in_other_case(p);
            let f = &mut p.folders[0];
            match quiet {
                true => drop(f.unticked.insert("docs/Beds.md".into())),
                false => f.unproven = Default::default(),
            }
        });
        assert!(h.query_by_label_contains("differs only by case").is_none());
        h.get_by_role_and_label(Role::CheckBox, &format!("{REPLACES}, in app"));
    }
}

/// The window remembers which lists were open, and one of nothing but new
/// files is closed.
#[test]
fn it_shows_also_after_a_preview_that_kept_its_list_closed() {
    let (fake, mut h) = preview(|_| {});
    assert!(h.query_by_label_contains("src/new.rs").is_none());
    fake.update(|s| {
        let mut p = sample_preview(s);
        in_other_case(&mut p);
        s.transfer = TransferState::Ready(p);
    });
    h.run();
    h.get_by_label(&format!("{REPLACES}, in app"));
}

#[test]
fn and_so_it_does_in_a_batch() {
    let batch = |s: &mut UiState, change: fn(&mut Preview)| {
        let mut b = push_batch(s);
        for p in b.items.iter_mut().filter_map(|i| i.preview.as_mut()) {
            let p = Arc::make_mut(p);
            let f = &mut p.folders[0];
            f.plan.changes = vec![Change::Add(file("new.md"))];
            (f.newer, f.unticked) = Default::default();
            change(p);
        }
        s.transfer = TransferState::Batch(b);
    };
    let fake = FakeBackend::seeded();
    fake.update(|s| batch(s, |_| {}));
    let mut h = ui_harness(fake.clone());
    assert!(h.query_by_label_contains("new.md").is_none());
    fake.update(|s| batch(s, in_other_case));
    h.run();
    assert!(h.get_all_by_label_contains(REPLACES).count() > 0);
}
