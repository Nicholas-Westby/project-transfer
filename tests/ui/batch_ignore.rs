//! The ignore dialog over a batch's preview: one pattern, tried on every
//! project before it is added.

use crate::ui_support::a11y::{ignores, line};
use crate::ui_support::batch::sync_batch;
use crate::ui_support::{FakeBackend, changed, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, BatchStep, TransferState};
use project_transfer::manifest::Change;
use project_transfer::transfer::Replaced;
use project_transfer::ui::App;
use std::sync::Arc;

/// garden-planner pushing and seed-catalog pulling, as `sync_batch` has
/// them.
fn batch_harness() -> (Arc<FakeBackend>, Harness<'static, App>) {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Batch(sync_batch(s)));
    let h = ui_harness(fake.clone());
    (fake, h)
}

fn type_pattern(h: &mut Harness<'static, App>, text: &str) {
    let field = h.get_by_role_and_label(Role::TextInput, "Pattern");
    field.focus();
    field.type_text(text);
    h.run();
}

#[test]
fn a_file_in_a_batch_is_ignored_in_every_project_it_matches() {
    let (fake, mut h) = batch_harness();
    // garden-planner removes files, so its lists are open from the start.
    line(&h, "README.md").hover();
    h.run();
    h.get_by_label("Ignore README.md in app of garden-planner…")
        .click();
    h.run();
    let d = h.state().view.ignore.clone().expect("the dialog opens");
    assert_eq!(d.pattern, "/README.md");
    h.get_by_label("Leaves out 1 file of this project:");
    h.get_by_label("All projects").click();
    h.run();
    // seed-catalog has a README.md of its own.
    h.get_by_label("Leaves out 2 files of these projects:");
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    h.get_by_label("Add to ignore list").click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![Action::AddIgnore {
            project: None,
            pattern: "/README.md".into(),
            alongside: None
        }]
    );
    assert!(h.state().view.ignore.is_none());
}

#[test]
fn a_typed_pattern_lists_its_matches_under_each_project() {
    let (fake, mut h) = batch_harness();
    h.get_by_label("Ignore files…").click();
    h.run();
    h.get_by_label("Type a pattern to see which files of these projects it leaves out.");
    let before = h.get_all_by_label("seed-catalog").count();
    type_pattern(&mut h, "*.csv");
    // garden-planner's tomato.csv, and seed-catalog's seeds.csv.
    h.get_by_label("Leaves out 2 files of these projects:");
    assert_eq!(h.get_all_by_label("seed-catalog").count(), before + 1);
    type_pattern(&mut h, "x");
    h.get_by_label_contains("Nothing in these projects matches.");
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}

#[test]
fn a_batch_sending_everything_offers_no_ignore() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let mut b = sync_batch(s);
        for p in b.items.iter_mut().filter_map(|i| i.preview.as_mut()) {
            Arc::make_mut(p).request.send_everything = true;
        }
        s.transfer = TransferState::Batch(b);
    });
    let mut h = ui_harness(fake);
    assert!(h.query_by_label("Ignore files…").is_none());
    line(&h, "README.md").hover();
    h.run();
    assert!(ignores(&h).is_empty());
}

#[test]
fn comparing_the_batch_again_closes_the_dialog() {
    let (fake, mut h) = batch_harness();
    h.get_by_label("Ignore files…").click();
    h.run();
    assert!(h.state().view.ignore.is_some());
    fake.update(|s| {
        if let TransferState::Batch(b) = &mut s.transfer {
            b.step = BatchStep::Comparing;
        }
    });
    // Its spinner never stops asking for frames.
    h.run_steps(2);
    assert!(h.state().view.ignore.is_none());
}

#[test]
fn a_file_still_replaced_says_which_project_it_is_in() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let mut b = sync_batch(s);
        // A file here takes the place of a folder on the other computer.
        let p = Arc::make_mut(b.items[0].preview.as_mut().unwrap());
        let Change::Update { entry, .. } = changed("build") else {
            unreachable!()
        };
        p.folders[0].plan.changes.push(Change::Replace { entry });
        p.folders[0].replaced.push(Replaced {
            rel: "build".into(),
            files: 3,
            ignored: 0,
            by: "a file".into(),
            was_folder: true,
        });
        s.transfer = TransferState::Batch(b);
    });
    let mut h = ui_harness(fake);
    h.get_by_label("Ignore files…").click();
    h.run();
    type_pattern(&mut h, "/build/");
    h.get_by_label_contains("In garden-planner, build would still be replaced");
}
