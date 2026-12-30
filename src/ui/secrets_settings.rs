//! The part of Settings that lists the shared secrets and who gets them.
//! Each is saved in a sheet of its own, not with the other settings.

use super::secret_draft::SecretDraft;
use super::theme::Palette;
use super::{App, Confirm, dialogs, focus, links, rows, said, widgets};
use crate::core::UiState;
use crate::model::{Command, Project};
use crate::secrets::{self, MAX_SECRETS, Secret};
use egui::{RichText, Ui};

/// Some commands by name: "Deploy in garden and 2 more".
pub(super) fn some_of(commands: &[(&Project, &Command)]) -> Option<String> {
    let said = |(p, c): &(&Project, &Command)| format!("{} in {}", c.label, p.name);
    match commands {
        [] => None,
        [one] => Some(said(one)),
        [one, two] => Some(format!("{} and {}", said(one), said(two))),
        [one, rest @ ..] => Some(format!("{} and {} more", said(one), rest.len())),
    }
}

/// The commands that get it.
fn users(all: &[Project], secret: &Secret) -> Option<String> {
    some_of(&secrets::users(all, secret.id))
}

/// Asks before the shared secret goes, and says which commands lose it.
pub(super) fn confirm_deletion(ui: &mut Ui, all: &[Project], secret: &Secret) -> Option<bool> {
    let lost = match users(all, secret) {
        Some(users) => format!("{users} will run without it. "),
        None => String::new(),
    };
    dialogs::confirm(
        ui,
        "confirm",
        &format!("Delete shared secret {}?", secret.name),
        &format!("{lost}Its value can't be brought back."),
        "Delete secret",
        true,
    )
}

impl App {
    pub(super) fn secrets_section(&mut self, ui: &mut Ui, s: &UiState) {
        super::settings::section(ui, "Shared secrets");
        widgets::small_muted(
            ui,
            "A value that several commands need, such as an access token, saved once. Only the \
             commands you add it to get it, and it isn't sent to other computers.",
        );
        ui.add_space(4.0);
        // Delete goes with its row, and another line comes with a new one.
        let list = |ui: &mut Ui| self.secrets_list(ui, s);
        let ((), lost) = focus::watch(ui, "secrets", list);
        let full = s.secrets.len() >= MAX_SECRETS;
        let add = |ui: &mut Ui| ui.add_enabled(!full, egui::Button::new("Add a secret"));
        let add = focus::keep(ui, "add a secret", add);
        if add.clicked() {
            self.view.secret = Some(SecretDraft::new());
        }
        if lost {
            add.request_focus();
        }
        if full {
            let most = format!("{MAX_SECRETS} secrets is the most. Delete one to add another.");
            widgets::small_muted(ui, most);
        }
    }

    fn secrets_list(&mut self, ui: &mut Ui, s: &UiState) {
        let pal = Palette::of(ui.ctx());
        for secret in &s.secrets {
            let kept = ("secret", secret.id);
            focus::keep(ui, kept, |ui| {
                // One item: the name, and who gets it right under that.
                ui.spacing_mut().item_spacing.y = 0.0;
                let row = rows::Ends::new(ui, ("secret", secret.id)).wrap();
                let name = |ui: &mut Ui| {
                    ui.label(RichText::new(&secret.name).monospace().color(pal.ink));
                };
                row.show(ui, name, |ui| {
                    let edit = widgets::quiet(ui, "Edit", Some(pal.route));
                    if said::named(edit, &format!("Edit the secret {}", secret.name)).clicked() {
                        self.view.secret = Some(SecretDraft::of(secret, &s.projects));
                    }
                    links::room(ui);
                    let delete = widgets::quiet(ui, "Delete", Some(pal.removed));
                    let words = format!("Delete the secret {}", secret.name);
                    if said::named(delete, &words).clicked() {
                        self.view.confirm = Some(Confirm::DeleteSecret(secret.id));
                    }
                });
                let used = match users(&s.projects, secret) {
                    Some(users) => format!("Goes to {users}."),
                    None => "No command gets it yet.".into(),
                };
                widgets::small_muted(ui, used);
            });
            ui.add_space(6.0);
        }
    }
}
