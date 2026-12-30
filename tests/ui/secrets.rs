//! Shared secrets: made in Settings or in a command's sheet, and given to
//! the commands that their user adds them to.

use crate::ui_support::a11y::focused_name;
use crate::ui_support::remote::{DEPS, HOOKS};
use crate::ui_support::secrets::{registry, token, with};
use crate::ui_support::*;
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::command_text::CommandText;
use project_transfer::core::Action;
use project_transfer::secrets::Secret;
use project_transfer::ui::{App, Backend};
use std::sync::Arc;

fn window() -> (Arc<FakeBackend>, Harness<'static, App>) {
    let fake = FakeBackend::seeded();
    fake.update(with);
    let h = ui_harness(fake.clone());
    (fake, h)
}

fn click(h: &mut Harness<'static, App>, label: &str) {
    let all = h.get_all_by_role_and_label(Role::Button, label);
    all.last().unwrap().click_accesskit();
    h.run_ok();
}

fn settings(h: &mut Harness<'static, App>) {
    click(h, "Settings");
    click(h, "Advanced");
}

fn kind(label: &str) -> Role {
    match label {
        "Name of the secret" | "Search commands" => Role::TextInput,
        _ => Role::PasswordInput,
    }
}

fn fill(h: &mut Harness<'static, App>, label: &str, text: &str) {
    // The one in the sheet: the page under it has a search too.
    let all = h.get_all_by_role_and_label(kind(label), label);
    let field = all.last().unwrap();
    field.focus();
    field.type_text(text);
    h.run_ok();
}

fn box_of(h: &Harness<'static, App>, label: &str) -> bool {
    let b = h.get_by_role_and_label(Role::CheckBox, label);
    b.accesskit_node().toggled() == Some(Toggled::True)
}

fn click_box(h: &mut Harness<'static, App>, label: &str) {
    h.get_by_role_and_label(Role::CheckBox, label)
        .click_accesskit();
    h.run_ok();
}

fn saved(fake: &FakeBackend) -> Vec<Action> {
    fake.actions()
}

fn text_of(fake: &FakeBackend) -> CommandText {
    let s = fake.snapshot();
    let c = s.projects[0].commands.iter().find(|c| c.id == DEPS);
    c.unwrap().text()
}

/// The commands that name it stand first, and ticking one is what gives it
/// the secret: a script that names it gets nothing by that.
#[test]
fn a_secret_goes_to_the_commands_that_are_ticked_for_it() {
    let (fake, mut h) = window();
    let project = fake.snapshot().projects[0].id;
    settings(&mut h);
    h.get_by_label("Goes to Fetch dependencies in garden-planner.");
    h.get_by_label("No command gets it yet.");
    click(&mut h, "Edit the secret CONFIG_REGISTRY");
    let [deps, hooks] = ["Fetch dependencies", "Install git hooks"];
    let [deps, hooks] = [deps, hooks].map(|c| format!("{c} in garden-planner"));
    assert!(!box_of(&h, &deps));
    h.get_by_label("Runs for Desktop Swift Heron too.");
    let top = |label: &str| h.get_by_label(label).rect().top();
    assert!(top(&deps) < top("Other commands") && top("Other commands") < top(&hooks));
    for command in [&deps, &hooks] {
        let b = h.get_by_role_and_label(Role::CheckBox, command);
        b.click_accesskit();
        h.run_ok();
    }
    h.get_by_label("From now on this command stays on this computer.");
    click(&mut h, "Save secret");
    let to = vec![(project, DEPS), (project, HOOKS)];
    assert_eq!(saved(&fake), [Action::SaveSecret(registry(), Some(to))]);
    // Back where it was opened.
    h.get_by_label("Add a secret");
}

/// With many commands, the ones that have nothing to do with it wait to be
/// asked for, and a search finds one among them.
#[test]
fn a_long_list_of_commands_opens_when_it_is_asked_for() {
    let (fake, mut h) = window();
    fake.update(|s| {
        let all = &mut s.projects[0].commands;
        let hooks = all.iter().find(|c| c.id == HOOKS).unwrap().clone();
        for n in 0..12 {
            let mut c = hooks.clone();
            c.id = project_transfer::model::CommandId::from_u128(900 + n);
            c.label = format!("Task {n}");
            all.push(c);
        }
    });
    settings(&mut h);
    click(&mut h, "Edit the secret CONFIG_REGISTRY");
    assert!(h.query_by_label("Task 3 in garden-planner").is_none());
    click(&mut h, "Show 13 other commands");
    h.get_by_label("Task 3 in garden-planner");
    fill(&mut h, "Search commands", "task 11");
    h.get_by_label("Task 11 in garden-planner");
    assert!(h.query_by_label("Task 3 in garden-planner").is_none());
}

#[test]
fn a_secret_needs_a_name_of_its_own_and_a_value() {
    let (fake, mut h) = window();
    settings(&mut h);
    click(&mut h, "Add a secret");
    click(&mut h, "Add secret");
    h.get_by_label_contains("Enter a name for the secret");
    h.get_by_label_contains("Enter the value");
    fill(&mut h, "Name of the secret", "github_token");
    h.get_by_label_contains("There is already a secret called GITHUB_TOKEN");
    fill(&mut h, "Name of the secret", "_2");
    fill(&mut h, "Value of the secret", "a b");
    assert!(saved(&fake).is_empty());
    h.key_press(egui::Key::Enter);
    h.run_ok();
    let all = saved(&fake);
    let [Action::SaveSecret(Secret { name, value, .. }, Some(to))] = all.as_slice() else {
        panic!("{all:?}");
    };
    assert_eq!((name.as_str(), value.as_str()), ("github_token_2", "a b"));
    assert!(to.is_empty());
}

/// No screen reader reads it out, until its user has it shown.
#[test]
fn a_value_is_hidden_until_it_is_asked_for_and_keeps_its_lines() {
    let (fake, mut h) = window();
    settings(&mut h);
    click(&mut h, "Edit the secret GITHUB_TOKEN");
    let value = |h: &Harness<'static, App>, role: Role| {
        let field = h.get_by_role_and_label(role, "Value of the secret");
        field.accesskit_node().value().unwrap_or_default()
    };
    assert!(!value(&h, Role::PasswordInput).contains("ghp"));
    let field = h.get_by_role_and_label(Role::PasswordInput, "Value of the secret");
    field.focus();
    h.run_ok();
    h.key_combination_modifiers(egui::Modifiers::COMMAND, &[egui::Key::A]);
    h.event(egui::Event::Paste("-----BEGIN-----\nkey\n".into()));
    h.run_ok();
    h.get_by_role_and_label(Role::CheckBox, "Show the value")
        .click_accesskit();
    h.run_ok();
    assert_eq!(
        value(&h, Role::MultilineTextInput),
        "-----BEGIN-----\nkey\n"
    );
    click(&mut h, "Save secret");
    let all = saved(&fake);
    let [Action::SaveSecret(secret, _)] = all.as_slice() else {
        panic!("{all:?}");
    };
    assert_eq!(secret.value, "-----BEGIN-----\nkey\n");
}

/// In a command's sheet, the ones its script names stand first, a click
/// adds one and the box for the command's own value goes.
#[test]
fn a_command_is_given_a_secret_in_its_own_sheet() {
    let (fake, mut h) = window();
    click(&mut h, "Edit Fetch dependencies");
    h.get_by_label("CONFIG_REGISTRY saved value");
    click(
        &mut h,
        "Use the shared secret of this name, CONFIG_REGISTRY",
    );
    assert!(h.query_by_label("CONFIG_REGISTRY saved value").is_none());
    click(&mut h, "Remove the shared secret GITHUB_TOKEN");
    h.get_by_label_contains("stays on this computer: transfers don't send it");
    click(&mut h, "Save command");
    let mut text = text_of(&fake).tidied();
    text.local.secrets = vec![registry().id];
    let project = fake.snapshot().projects[0].id;
    let edit = Action::EditCommand(project, DEPS, text);
    assert_eq!(fake.actions(), [edit]);
}

/// With one that the script doesn't name, it isn't said that it reads it.
#[test]
fn a_command_says_which_of_its_secrets_its_script_does_not_name() {
    let (fake, mut h) = window();
    fake.update(|s| {
        let c = s.projects[0].commands.iter_mut().find(|c| c.id == DEPS);
        let local = &mut c.unwrap().remote.as_mut().unwrap().local;
        local.secrets.push(registry().id);
    });
    click(&mut h, "Edit Fetch dependencies");
    let not = h.get_all_by_label_contains("The script doesn't name it.");
    let not: Vec<_> = not.map(|n| n.rect()).collect();
    assert_eq!(not.len(), 1, "{not:?}");
    let token = h.get_by_label("Remove the shared secret GITHUB_TOKEN");
    let below = not[0].top() - token.rect().bottom();
    assert!((-2.0..20.0).contains(&below), "{below}");
}

/// Under a new name it fills nothing in the scripts that say the old one.
#[test]
fn a_new_name_for_a_secret_says_whose_script_still_has_the_old_one() {
    let (fake, mut h) = window();
    fake.update(|s| {
        let c = s.projects[0].commands.iter_mut().find(|c| c.id == DEPS);
        c.unwrap().line = "gh release create --token \"$GITHUB_TOKEN\"".into();
    });
    settings(&mut h);
    click(&mut h, "Edit the secret GITHUB_TOKEN");
    let caution = "The script of Fetch dependencies in garden-planner still says GITHUB_TOKEN";
    assert!(h.query_by_label_contains(caution).is_none());
    fill(&mut h, "Name of the secret", "_2");
    h.get_by_label_contains(caution);
    // It goes without the secret then, and there is nothing to change.
    click_box(&mut h, "Fetch dependencies in garden-planner");
    assert!(h.query_by_label_contains(caution).is_none());
}

/// The button that was pressed goes with its row, or moves down by one.
#[test]
fn the_keyboard_stays_in_the_list_of_secrets() {
    let (fake, mut h) = window();
    settings(&mut h);
    let press = |h: &mut Harness<'static, App>, label: &str| {
        let all = h.get_all_by_role_and_label(Role::Button, label);
        all.last().unwrap().focus();
        h.run_ok();
        h.key_press(egui::Key::Enter);
        h.run_ok();
    };
    press(&mut h, "Delete the secret GITHUB_TOKEN");
    press(&mut h, "Delete secret");
    fake.update(|s| s.secrets.retain(|secret| secret.id != token().id));
    h.run_ok();
    h.run_ok();
    assert_eq!(focused_name(&h), "Add a secret");
    press(&mut h, "Add a secret");
    fill(&mut h, "Name of the secret", "DEPLOY_KEY");
    fill(&mut h, "Value of the secret", "key");
    press(&mut h, "Add secret");
    let all = saved(&fake);
    let Some(Action::SaveSecret(made, _)) = all.last() else {
        panic!("{all:?}");
    };
    fake.update(|s| s.secrets.push(made.clone()));
    h.run_ok();
    h.run_ok();
    assert_eq!(focused_name(&h), "Add a secret");
}

/// The value the command had for itself moves to the shared secret, which
/// it then gets, and the sheet is as it was left.
#[test]
fn a_new_secret_takes_over_the_value_a_command_had() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let all = &mut s.projects[0].commands;
        let c = all.iter_mut().find(|c| c.id == DEPS).unwrap();
        c.line = "npm ci --registry \"$CONFIG_REGISTRY\"".into();
    });
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Edit Fetch dependencies");
    fill(&mut h, "CONFIG_REGISTRY saved value", "https://npm.test");
    click(&mut h, "Add a shared secret…");
    h.get_by_label("New shared secret");
    click(&mut h, "Add secret");
    let all = saved(&fake);
    let [Action::SaveSecret(secret, None)] = all.as_slice() else {
        panic!("{all:?}");
    };
    assert_eq!(secret.name, "CONFIG_REGISTRY");
    assert_eq!(secret.value, "https://npm.test");
    let secret = secret.clone();
    fake.update(|s| s.secrets = vec![secret.clone()]);
    h.run_ok();
    h.get_by_label("Edit command");
    h.get_by_label("Remove the shared secret CONFIG_REGISTRY");
    assert!(h.query_by_label("CONFIG_REGISTRY saved value").is_none());
    click(&mut h, "Save command");
    let all = fake.actions();
    let Some(Action::EditCommand(_, _, text)) = all.last() else {
        panic!("{all:?}");
    };
    assert_eq!(text.local.secrets, [secret.id]);
}

#[test]
fn escape_leaves_a_secret_as_it_was_and_the_sheet_under_it_open() {
    let (fake, mut h) = window();
    click(&mut h, "Edit Fetch dependencies");
    click(&mut h, "Add a shared secret");
    let new = h.get_by_role_and_label(Role::MenuItem, "New shared secret…");
    new.click_accesskit();
    h.run_ok();
    h.get_by_label("New shared secret");
    h.key_press(egui::Key::Escape);
    h.run_ok();
    h.get_by_label("Edit command");
    assert!(fake.actions().is_empty());
}

#[test]
fn deleting_a_secret_says_who_goes_without_it() {
    let (fake, mut h) = window();
    settings(&mut h);
    click(&mut h, "Delete the secret GITHUB_TOKEN");
    h.get_by_label_contains("Fetch dependencies in garden-planner will run without it.");
    click(&mut h, "Delete secret");
    assert_eq!(saved(&fake), [Action::DeleteSecret(token().id)]);
}
