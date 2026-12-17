//! Explain a path: what it answers in an editor and in a preview, and
//! that asking changes nothing.

use super::chains::{click, enter};
use crate::ui_support::a11y::focused_name;
use crate::ui_support::{FakeBackend, sample_preview, ui_harness};
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, TransferState};
use project_transfer::ignore_rules::Conditional;
use project_transfer::ignore_rules::explain::Evidence;
use project_transfer::manifest::Manifest;

#[test]
fn explaining_a_path_in_a_preview_cannot_change_the_rules() {
    let f = FakeBackend::seeded();
    f.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    let mut h = ui_harness(f.clone());
    click(&mut h, "Explain a path…");
    enter(&mut h, "Relative path", "app/bin/debug/out");
    click(&mut h, "Check path");
    h.get_by_label("Ignored · Built-in pattern · bin/");
    h.get_by_label("app/bin/ was skipped.");
    click(&mut h, "Close");
    assert!(f.actions().is_empty());
}

#[test]
fn project_explanation_uses_edits_and_leaves_the_draft_open() {
    let f = FakeBackend::seeded();
    let mut h = ui_harness(f.clone());
    click(&mut h, "Project ignores");
    enter(&mut h, "New pattern", "drafts/");
    h.get_by_label("Explain a path").click_accesskit();
    h.run_ok();
    enter(&mut h, "Relative path", "drafts/doc");
    click(&mut h, "Check path");
    let actions = f.actions();
    let [Action::ExplainPath(q)] = actions.as_slice() else {
        panic!("{actions:?}")
    };
    assert!(q.rules.local(&q.path, None).unwrap().ignored);
    assert!(q.root.is_some());
    h.get_by_label("Save ignores");
}

#[test]
fn enter_checks_the_path_and_keeps_the_keyboard_in_its_field() {
    let f = FakeBackend::seeded();
    f.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    let mut h = ui_harness(f.clone());
    click(&mut h, "Explain a path…");
    enter(&mut h, "Relative path", "app/bin/debug/out");
    h.key_press(egui::Key::Enter);
    h.run_ok();
    h.get_by_label("Ignored · Built-in pattern · bin/");
    assert_eq!(focused_name(&h), "Relative path", "for the next path");
    click(&mut h, "Close");

    let f = FakeBackend::seeded();
    let mut h = ui_harness(f.clone());
    click(&mut h, "Project ignores");
    h.get_by_label("Explain a path").click_accesskit();
    h.run_ok();
    enter(&mut h, "Relative path", "drafts/doc");
    h.key_press(egui::Key::Enter);
    h.run_ok();
    assert!(matches!(f.actions().as_slice(), [Action::ExplainPath(_)]));
    assert_eq!(focused_name(&h), "Relative path");
}

#[test]
fn a_skipped_folder_is_one_however_its_path_is_typed() {
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.me.removed_default_ignores.push("bin/".into());
        s.me.conditional_ignores = vec![Conditional::new("bin/", "*.csproj")];
        let mut preview = sample_preview(s);
        let ignored = &mut preview.folders[0].ignored;
        let names = [(0, "Planner.csproj".to_string())].into();
        let peer = Manifest {
            conditions: Some([("src".to_string(), vec![0])].into()),
            markers: [("src".to_string(), names)].into(),
            ..Default::default()
        };
        ignored.dirs = vec!["src/bin".to_string()].into();
        ignored.evidence = Evidence::pair(&peer, &Manifest::default(), false).into();
        s.transfer = TransferState::Ready(preview);
    });
    let mut h = ui_harness(f);
    click(&mut h, "Explain a path…");
    // As a Windows user types it, and without the slash that ends a folder.
    for typed in [r"src\bin", "/src/bin", "src/bin"] {
        enter(&mut h, "Relative path", typed);
        click(&mut h, "Check path");
        h.get_by_label("Ignored · Built-in condition · bin/ alongside *.csproj");
        h.get_by_label_contains("src/bin/ was skipped. Matched Planner.csproj on ");
        let field = h.get_by_role_and_label(Role::TextInput, "Relative path");
        assert_eq!(field.accesskit_node().value().as_deref(), Some("src/bin/"));
    }
}
