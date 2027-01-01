//! What a command's sheet has of this computer's own: the values it keeps
//! for the script, the shared secrets it gets, how often it may start and
//! whether other computers can read it.

use super::command_fields::rate_limit;
use super::preview_view::small_ticks;
use super::secret_draft::SecretDraft;
use super::secret_sheet::{add_to, hidden};
use super::theme::Palette;
use super::tick_mark::{self, choice_note, grouped};
use super::{focus, marks, menu, rows, said, widgets};
use crate::command_inputs::configuration;
use crate::command_text::CommandText;
use crate::secrets::{Secret, named_in, read_as};
use egui::{Label, RichText, TextEdit, Ui};

const STAYS: &str = "A command with a saved value, a shared secret or a hidden script stays on \
    this computer: transfers don't send it, and they delete the copies other computers have.";

/// `asked` takes the draft of a new shared secret, where one can be made.
pub(super) fn local_settings(
    ui: &mut Ui,
    text: &mut CommandText,
    all: &[Secret],
    asked: Option<&mut Option<SecretDraft>>,
) {
    let muted = Palette::of(ui.ctx()).muted();
    // PowerShell also reads it without `env:`, but only once it has a value.
    let help = format!(
        "For a value saved with this project, use a variable that starts with `CONFIG_`, such \
         as `\"{}\"`.",
        read_as("CONFIG_SERVER")
    );
    ui.add(Label::new(small_ticks(&help, muted)).wrap());
    saved_values(ui, text, all);
    shared_secrets(ui, text, all, asked);
    ui.add_space(8.0);
    // After all that is about the script's variables: between the two
    // hints, the second would read as being about the limit.
    rate_limit(
        ui,
        &mut text.minimum_s,
        "Applies to every start, including retries. A step that hits its limit ends the chain.",
    );
    ui.add_space(8.0);
    grouped(ui, |ui| {
        tick_mark::checkbox(
            ui,
            &mut text.local.hidden,
            "Hide script from other computers",
        );
        if text.local.hidden {
            choice_note(
                ui,
                "Its name, description, inputs and output still show, and so do copies sent earlier. A shared script's library entry and links stay here too.",
            );
        }
    });
    // Said as it is for a ticked computer, before the copies elsewhere go.
    // A variable the script only names has no value to keep here.
    if !text.local.for_line(&text.line).empty() {
        widgets::small_muted(ui, STAYS);
    }
    ui.add_space(8.0);
    tick_mark::explained(
        ui,
        &mut text.confirm,
        "Confirm every local run",
        "Shows the script before each run you start here. A chain shows all of its steps once. \
         Runs that other computers start have an approval of their own.",
    );
}

/// A box for each value that the script names, but for one that a shared
/// secret of its name fills.
fn saved_values(ui: &mut Ui, text: &mut CommandText, all: &[Secret]) {
    let mut saves = false;
    for input in configuration(&text.line) {
        let name = &input.var;
        let shared = all.iter().find(|s| s.name == *name);
        if shared.is_some_and(|s| text.local.secrets.contains(&s.id)) {
            continue;
        }
        saves = true;
        let value = text.local.values.entry(name.clone()).or_default();
        widgets::next_label(ui, name);
        let r = widgets::field(
            ui,
            TextEdit::singleline(value)
                .password(true)
                .desired_width(f32::INFINITY),
        );
        hidden(ui, &r, &format!("{name} saved value"));
        if let Some(secret) = shared {
            let words = "Use the shared secret of this name";
            let route = Palette::of(ui.ctx()).route;
            let r = widgets::quiet(ui, words, Some(route));
            if said::named(r, &format!("{words}, {name}")).clicked() {
                add_to(text, secret);
            }
        }
    }
    if saves {
        widgets::small_muted(
            ui,
            "Saved values stay here. Settings and backups store them as plain text.",
        );
    }
}

/// The shared secrets that the command gets, and a way to add one.
fn shared_secrets(
    ui: &mut Ui,
    text: &mut CommandText,
    all: &[Secret],
    asked: Option<&mut Option<SecretDraft>>,
) {
    let gets = |text: &CommandText, s: &Secret| text.local.secrets.contains(&s.id);
    if all.is_empty() && asked.is_none() {
        return;
    }
    widgets::next_label(ui, "Shared secrets");
    let pal = Palette::of(ui.ctx());
    let mut off = None;
    for secret in all.iter().filter(|s| gets(text, s)) {
        focus::keep(ui, ("gets", secret.id), |ui| {
            let row = rows::Ends::new(ui, ("gets", secret.id)).wrap();
            let name = |ui: &mut Ui| ui.label(RichText::new(&secret.name).monospace());
            row.show(ui, name, |ui| {
                let remove = widgets::quiet(ui, "Remove", Some(pal.removed));
                let words = format!("Remove the shared secret {}", secret.name);
                if said::named(remove, &words).clicked() {
                    off = Some(secret.id);
                }
            });
            // One that was renamed since shows here too.
            if !named_in(&text.line, &secret.name) {
                let help = format!(
                    "The script doesn't name it. There it is `{}`; programs the script starts \
                     get it all the same.",
                    read_as(&secret.name)
                );
                ui.add(Label::new(small_ticks(&help, pal.muted())).wrap());
            }
        });
    }
    if let Some(id) = off {
        text.local.secrets.retain(|s| *s != id);
    }
    // What the script names first: that is what it is missing.
    let mut others: Vec<&Secret> = all.iter().filter(|s| !gets(text, s)).collect();
    others.sort_by_key(|s| !named_in(&text.line, &s.name));
    ui.horizontal_wrapped(|ui| {
        focus::keep(ui, "add a secret", |ui| {
            add_secret(ui, text, &others, asked)
        });
    });
}

fn add_secret(
    ui: &mut Ui,
    text: &mut CommandText,
    others: &[&Secret],
    asked: Option<&mut Option<SecretDraft>>,
) {
    const ADD: &str = "Add a shared secret";
    // It takes over the first value that the script names and that no
    // shared secret has yet.
    let new = |text: &CommandText| {
        let free = |name: &str| !others.iter().any(|s| s.name == name);
        let named = configuration(&text.line).into_iter().map(|i| i.var);
        let mut own = named.filter(|name| free(name) && text.local.values.contains_key(name));
        let name = own.next().unwrap_or_default();
        let value = text.local.values.get(&name).cloned().unwrap_or_default();
        SecretDraft::for_command(name, value)
    };
    if others.is_empty() {
        if let Some(asked) = asked
            && ui.button(format!("{ADD}…")).clicked()
        {
            *asked = Some(new(text));
        }
        return;
    }
    let r = widgets::dropdown(ui, RichText::new(ADD), true);
    let tall = menu::room(ui, &r).y;
    menu::under(&r, ADD).show(|ui| {
        menu::list(ui, tall, |ui| {
            for secret in others {
                let words = RichText::new(&secret.name).monospace();
                if marks::choice(ui, false, words).clicked() {
                    add_to(text, secret);
                }
            }
            if let Some(asked) = asked {
                ui.separator();
                if ui.button("New shared secret…").clicked() {
                    *asked = Some(new(text));
                }
            }
        });
    });
}
