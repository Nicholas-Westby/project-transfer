//! Everything that takes a click is large enough to hit, or far enough
//! from the next thing (WCAG 2.5.8): 24 points either way, or a 24-point
//! circle at its centre that touches no other such circle.

use crate::ui_support::a11y::{name, nodes};
use crate::ui_support::{FakeBackend, NoPicker, build, sample_preview, ui_harness};
use egui::{Pos2, Rect};
use egui_kittest::kittest::NodeT;
use project_transfer::core::TransferState;

const LEAST: f32 = 24.0;

fn small_and_crowded(targets: &[(String, Rect)]) -> Vec<String> {
    let mut out = Vec::new();
    for (i, (n, r)) in targets.iter().enumerate() {
        if r.width() >= LEAST && r.height() >= LEAST {
            continue;
        }
        let c: Pos2 = r.center();
        for (j, (m, s)) in targets.iter().enumerate() {
            // Two circles of 12 points' radius touch closer than 24.
            if i != j && c.distance(s.center()) < LEAST {
                out.push(format!("{n} at {r:?} is small and close to {m} at {s:?}"));
            }
        }
    }
    out
}

/// Whether `n` is inside the dialog `dialog`.
fn within(n: &egui_kittest::Node<'_>, dialog: egui::accesskit::NodeId) -> bool {
    let mut at = n.accesskit_node().parent();
    while let Some(p) = at {
        if p.data().role() == egui::accesskit::Role::Dialog && local(&p) == dialog {
            return true;
        }
        at = p.parent();
    }
    false
}

/// The tree's own id of a node, the high half of the one it is known by.
fn local(n: &egui_kittest::kittest::AccessKitNode<'_>) -> egui::accesskit::NodeId {
    egui::accesskit::NodeId((u128::from(n.id()) >> 64) as u64)
}

/// What can be clicked on the surface on top: a sheet, when one shows,
/// for what is under it takes no clicks.
fn targets(h: &egui_kittest::Harness<'static, project_transfer::ui::App>) -> Vec<(String, Rect)> {
    let all = nodes(h);
    let top = all
        .iter()
        .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::Dialog)
        .map(|n| local(&n.accesskit_node()))
        .next_back();
    all.iter()
        .filter(|n| top.is_none_or(|d| within(n, d)))
        .filter(|n| {
            let a = n.accesskit_node();
            // Text that can be selected takes clicks too, but it is not a
            // control, and WCAG leaves text in a line out.
            a.role() != egui::accesskit::Role::Label
                && a.data().supports_action(egui::accesskit::Action::Click)
        })
        .filter_map(|n| {
            let b = n.accesskit_node().bounding_box()?;
            let r = Rect::from_min_max(
                Pos2::new(b.x0 as f32, b.y0 as f32),
                Pos2::new(b.x1 as f32, b.y1 as f32),
            );
            Some((name(n), r))
        })
        .collect()
}

#[test]
fn the_main_window_has_no_small_crowded_targets() {
    let h = ui_harness(FakeBackend::seeded());
    let bad = small_and_crowded(&targets(&h));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Names close together are the point of the compact view.
#[test]
fn the_compact_commands_have_no_small_crowded_targets_in_any_theme() {
    for (tag, theme) in crate::ui_support::pixels::themes() {
        let fake = FakeBackend::seeded();
        fake.update(|s| {
            s.me.theme = theme;
            crate::ui_support::compact::compact(s);
        });
        let h = ui_harness(fake);
        let bad = small_and_crowded(&targets(&h));
        assert!(bad.is_empty(), "{tag}: {}", bad.join("\n"));
    }
}

#[test]
fn a_preview_has_no_small_crowded_targets() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    // Tall enough that no line hides under the buttons below the list:
    // the tree gives a hidden line's place all the same.
    let h = build(fake, Box::new(NoPicker), [1100.0, 1600.0], 1.0, false);
    let bad = small_and_crowded(&targets(&h));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_proposal_of_ten_items_has_no_small_crowded_targets_in_any_theme() {
    for (tag, theme) in crate::ui_support::pixels::themes() {
        let fake = FakeBackend::seeded();
        fake.update(|s| {
            s.me.theme = theme;
            crate::ui_support::proposals::ten(s);
        });
        let mut h = build(fake, Box::new(NoPicker), [1100.0, 2600.0], 1.0, false);
        // A second on, when the Accepts take clicks.
        h.run_steps(5);
        h.run_ok();
        let bad = small_and_crowded(&targets(&h));
        assert!(bad.is_empty(), "{tag}: {}", bad.join("\n"));
    }
}
