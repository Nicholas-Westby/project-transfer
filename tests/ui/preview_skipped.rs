//! What a preview says of files that can't be copied when nothing else goes.
//! A check lists such a file as changed, so its user presses Push for it:
//! that the two copies match would be wrong, and say nothing of the file.

use crate::ui_support::batch::{finished_batch, push_batch};
use crate::ui_support::preview::{H, SKIPPED, only_skipped, preview};
use crate::ui_support::{FakeBackend, ui_harness};
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, Batch, TransferState};
use project_transfer::model::Direction;
use std::sync::Arc;

/// The window with a batch, after `change`.
fn batch(of: fn(&project_transfer::core::UiState) -> Batch, change: impl FnOnce(&mut Batch)) -> H {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let mut b = of(s);
        change(&mut b);
        s.transfer = TransferState::Batch(b);
    });
    ui_harness(fake)
}

#[test]
fn a_push_of_nothing_but_a_skipped_file_says_why_it_stays() {
    for only_chosen in [false, true] {
        let (fake, mut h) = preview(|p| {
            only_skipped(p);
            p.request.only_chosen = only_chosen;
        });
        h.get_by_label(
            "Nothing to push. Desktop Swift Heron already matches this computer, apart from what \
             is skipped.",
        );
        h.get_by_label(SKIPPED);
        h.get_by_label("Done").click();
        h.run();
        assert_eq!(fake.actions(), vec![Action::DismissTransfer]);
    }
}

#[test]
fn a_pull_says_why_a_name_stays_here() {
    let (_, h) = preview(|p| {
        only_skipped(p);
        p.request.direction = Direction::Pull;
        p.folders[0].left_in_place = std::mem::take(&mut p.folders[0].skipped);
    });
    h.get_by_label(
        "Nothing to pull. This computer already matches Desktop Swift Heron, apart from what is \
         skipped.",
    );
    h.get_by_label(SKIPPED);
}

#[test]
fn a_push_of_the_description_alone_says_it_too() {
    let (_, h) = preview(|p| {
        only_skipped(p);
        p.description = true;
    });
    h.get_by_label("The files already match, apart from what is skipped.");
    h.get_by_label(SKIPPED);
    h.get_by_label("Push the description to Desktop Swift Heron");
}

#[test]
fn a_batch_says_it_of_each_project() {
    let h = batch(push_batch, |b| {
        for i in &mut b.items {
            only_skipped(Arc::make_mut(i.preview.as_mut().unwrap()));
        }
    });
    h.get_by_label(
        "Nothing to push. Desktop Swift Heron already matches this computer, apart from what is \
         skipped.",
    );
    let each = "Already matches, apart from what is skipped";
    assert_eq!(h.get_all_by_label(each).count(), 2);
    assert_eq!(h.get_all_by_label(SKIPPED).count(), 2);
    for project in ["garden-planner", "tide-tables"] {
        h.get_by_label(&format!("Skipped (1 file) in {project}"));
    }
}

#[test]
fn a_batch_that_ended_says_it_too() {
    let h = batch(finished_batch, |b| {
        only_skipped(Arc::make_mut(b.items[1].preview.as_mut().unwrap()));
    });
    h.get_by_label("Already matched, apart from what is skipped.");
}

#[test]
fn however_many_are_skipped_the_button_stays_in_the_window() {
    let (_, h) = preview(|p| {
        only_skipped(p);
        let (_, why) = p.folders[0].skipped[0].clone();
        let many = (0..400).map(|n| (format!("Notes/{n}.md"), why.clone()));
        p.folders[0].skipped = many.collect();
    });
    let window = h.ctx.content_rect();
    assert!(window.contains_rect(h.get_by_label("Done").rect()));
}
