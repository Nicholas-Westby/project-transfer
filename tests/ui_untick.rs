//! Unticking lines of a transfer's preview: the boxes, what the counts and
//! the button then say, and a preview with nothing left ticked.

mod ui_support;

use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use project_transfer::core::{Action, TransferState};
use project_transfer::transfer::Preview;
use project_transfer::ui::App;
use std::sync::Arc;
use ui_support::batch::push_batch;
use ui_support::{FakeBackend, sample_preview, ui_harness};

fn id(n: u128) -> uuid::Uuid {
    uuid::Uuid::from_u128(n)
}

/// The sample push preview, open, after `change`.
fn preview(change: impl FnOnce(&mut Preview)) -> (Arc<FakeBackend>, Harness<'static, App>) {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let mut p = sample_preview(s);
        change(&mut p);
        s.transfer = TransferState::Ready(p);
    });
    let h = ui_harness(fake.clone());
    (fake, h)
}

/// Unticks every line of `p`.
fn untick_all(p: &mut Preview) {
    for f in &mut p.folders {
        f.unticked = f.plan.changes.iter().map(|c| c.rel().to_string()).collect();
    }
}

/// The box at the start of the line that reads `text`.
fn box_of<'a>(h: &'a Harness<'static, App>, text: &str) -> Node<'a> {
    let line = h.get_by_label(text).rect();
    let beside = |b: &Node| {
        let r = b.rect();
        r.right() <= line.left() + 1.0 && (line.top()..=line.bottom()).contains(&r.center().y)
    };
    let mut boxes = h.get_all_by_role(Role::CheckBox);
    boxes.find(beside).expect("a box at the line's start")
}

fn ticked(n: &Node) -> bool {
    n.accesskit_node().toggled() == Some(Toggled::True)
}

fn tick(rel: &str, ticked: bool) -> Action {
    Action::Tick {
        project: id(10),
        folder: id(20),
        rel: rel.into(),
        ticked,
    }
}

#[test]
fn a_file_newer_there_starts_unticked_and_its_box_ticks_it() {
    let (fake, mut h) = preview(|_| {});
    let readme = "README.md (newer on Desktop Swift Heron)";
    assert!(!ticked(&box_of(&h, readme)));
    assert!(ticked(&box_of(&h, "plants.json")));
    h.get_by_label(
        "1 file newer on Desktop Swift Heron is unticked, so it stays as it is. Tick it to \
         include it anyway.",
    );
    box_of(&h, readme).click();
    h.run();
    box_of(&h, "plants.json").click();
    h.run();
    assert_eq!(
        fake.actions(),
        vec![tick("README.md", true), tick("plants.json", false)]
    );
}

#[test]
fn a_ticked_file_newer_there_is_flagged_before_it_is_replaced() {
    let (_, h) = preview(|p| p.folders[0].unticked.clear());
    h.get_by_label(
        "1 file newer on Desktop Swift Heron will be replaced. Check before you continue.",
    );
    h.get_by_label("Changed (2 files)");
    h.get_by_label("Push 320 file changes to Desktop Swift Heron");
}

#[test]
fn with_every_line_unticked_there_is_nothing_to_push() {
    let (fake, mut h) = preview(untick_all);
    h.get_by_label("Every line is unticked, so there is nothing to push. Tick one to push it.");
    let push = h.get_by_label("Push 0 file changes to Desktop Swift Heron");
    assert!(push.accesskit_node().is_disabled());
    push.click();
    h.run();
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}

#[test]
fn a_description_still_goes_with_every_line_unticked() {
    let (fake, mut h) = preview(|p| {
        untick_all(p);
        p.description = true;
    });
    h.get_by_label("Push the description to Desktop Swift Heron")
        .click();
    h.run();
    assert_eq!(fake.actions(), vec![Action::Execute]);
}

#[test]
fn a_batch_with_every_line_unticked_has_nothing_to_run() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let mut b = push_batch(s);
        for p in b.items.iter_mut().filter_map(|i| i.preview.as_mut()) {
            untick_all(Arc::make_mut(p));
        }
        s.transfer = TransferState::Batch(b);
    });
    let h = ui_harness(fake);
    h.get_by_label("Every line is unticked, so there is nothing to push.");
    let push = h.get_by_label("Push 0 file changes to Desktop Swift Heron");
    assert!(push.accesskit_node().is_disabled());
}
