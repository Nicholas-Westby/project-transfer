//! Build a chain through the window, then review it before it runs.
mod ui_support;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::chain::{Args, When};
use project_transfer::core::Action;
use project_transfer::ui::Backend;
use ui_support::{FakeBackend, ui_harness};

#[test]
fn compose_groups_choose_conditions_and_review_the_actual_scripts() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    let click = |h: &mut egui_kittest::Harness<'static, project_transfer::ui::App>, name: &str| {
        h.get_all_by_label(name)
            .last()
            .unwrap_or_else(|| panic!("missing {name}"))
            .click_accesskit();
        h.run_ok();
    };
    click(&mut h, "Add command");
    click(&mut h, "Chain");
    let field = h.get_by_role_and_label(Role::TextInput, "Chain name");
    field.focus();
    field.type_text("Prepare workspace");
    h.run_ok();
    h.key_press(egui::Key::Escape);
    h.run_ok();
    h.get_by_label("Add chain");
    for cmd in ["Fetch dependencies", "Install git hooks"] {
        click(&mut h, "+ Add step for group 1");
        click(&mut h, cmd);
    }
    click(&mut h, "Move up step 1.2");
    click(&mut h, "All passed for step 1.2");
    click(&mut h, "On failure");
    click(&mut h, "+ Add group");
    click(&mut h, "+ Add step for group 2");
    click(&mut h, "Fetch dependencies");
    click(&mut h, "All passed for group 2");
    click(&mut h, "Always");
    click(&mut h, "+ Add step for group 2");
    click(&mut h, "Fetch dependencies");
    click(&mut h, "Remove step 2.1");
    click(&mut h, "Add chain");
    let actions = fake.actions();
    let [Action::SaveChain(pid, None, name, chain)] = &actions[..] else {
        panic!("{actions:?}")
    };
    let p = &fake.snapshot().projects[0];
    assert_eq!(name, "Prepare workspace");
    assert_eq!(*pid, p.id);
    assert_eq!(chain.groups.len(), 2);
    assert_eq!(chain.groups[0].steps[0].command, p.commands[0].id);
    assert_eq!(chain.groups[0].steps[1].when, When::Failure);
    assert_eq!(chain.groups[1].when, When::Always);
    assert_eq!(chain.groups[0].steps[0].when, When::Always);
    assert_eq!(chain.groups[1].steps[0].when, When::Always);
    let mut c = p.commands[0].clone();
    c.id = uuid::Uuid::new_v4();
    c.label = name.clone();
    c.line.clear();
    c.chain = Some(chain.clone());
    let id = c.id;
    fake.update(|s| s.projects[0].commands.insert(0, c));
    h.run_ok();
    click(&mut h, "Run Prepare workspace");
    h.get_all_by_label("git config core.hooksPath .githooks")
        .next()
        .unwrap();
    assert!(h.get_all_by_label("make deps").count() >= 2);
    assert_eq!(fake.actions().len(), 1);
    click(&mut h, "Run chain");
    assert_eq!(
        fake.actions().last(),
        Some(&Action::RunChain(
            *pid,
            id,
            chain.review(p).unwrap(),
            vec![Args::default(); 3]
        ))
    );
}
