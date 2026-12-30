//! Shared secrets: in Settings, in the sheet that makes one and in the
//! sheet of a command that gets some.

use super::{FakeBackend, shot};
use crate::ui_support::{remote, secrets};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

fn with_secrets() -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(secrets::with);
    f
}

fn light() -> Arc<FakeBackend> {
    let f = with_secrets();
    f.update(|s| s.me.theme = ThemeChoice::Light);
    f
}

fn click(h: &mut Harness<'static, App>, label: &str) {
    let all = h.get_all_by_role_and_label(Role::Button, label);
    all.last().unwrap().click_accesskit();
    h.run_ok();
}

fn settings(h: &mut Harness<'static, App>) {
    click(h, "Settings");
    click(h, "Advanced");
    h.get_by_label("Add a secret").scroll_to_me();
    h.run_ok();
}

fn command(h: &mut Harness<'static, App>) {
    click(h, "Edit Fetch dependencies");
    h.get_by_label("Hide script from other computers")
        .scroll_to_me();
    h.run_ok();
}

pub fn all(dir: &Path) {
    shot(dir, "53-secrets-settings", with_secrets(), settings);
    shot(dir, "53b-secrets-settings-light", light(), settings);
    shot(dir, "53c-secret-edit", with_secrets(), |h| {
        settings(h);
        click(h, "Edit the secret CONFIG_REGISTRY");
    });
    shot(dir, "53d-secret-new-flaws-light", light(), |h| {
        settings(h);
        click(h, "Add a secret");
        let name = h.get_by_role_and_label(Role::TextInput, "Name of the secret");
        name.type_text("github_token");
        h.run_ok();
        click(h, "Add secret");
    });
    shot(dir, "53e-secret-in-command", with_secrets(), command);
    shot(dir, "53f-secret-menu", with_secrets(), |h| {
        command(h);
        click(h, "Add a shared secret");
    });
    shot(
        dir,
        "53g-secret-new-for-command",
        FakeBackend::seeded(),
        |h| {
            click(h, "Edit Fetch dependencies");
            click(h, "Add a shared secret…");
        },
    );
    shot(dir, "53h-secret-delete", with_secrets(), |h| {
        settings(h);
        click(h, "Delete the secret GITHUB_TOKEN");
    });
    let named = with_secrets();
    named.update(|s| {
        let mut all = s.projects[0].commands.iter_mut();
        let c = all.find(|c| c.id == remote::DEPS).unwrap();
        c.line = "gh release create \"$INPUT_TAG\" --token \"$GITHUB_TOKEN\"".into();
    });
    shot(dir, "53i-secret-renamed", named, |h| {
        settings(h);
        click(h, "Edit the secret GITHUB_TOKEN");
        let name = h.get_by_role_and_label(Role::TextInput, "Name of the secret");
        name.type_text("_FOR_RELEASES");
    });
}
