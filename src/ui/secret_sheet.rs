//! The sheet that makes or changes a shared secret: its name, its value and
//! the commands that get it. It takes the place of the sheet it was opened
//! from, Settings or a command's own, which is as it was once this closes.

use super::command_fields::named;
use super::command_search::matches;
use super::preview_view::small_ticks;
use super::secret_draft::SecretDraft;
use super::theme::Palette;
use super::{App, Sheet, dialogs, focus, tick_mark, widgets};
use crate::command_text::CommandText;
use crate::core::{Action, UiState, name_list};
use crate::model::{Command, CommandId, Project, ProjectId};
use crate::secrets::{self, Secret, named_in, read_as};
use egui::{Label, Response, TextEdit, Ui};

/// The text of the command that `sheet` edits.
fn edited(sheet: &mut Sheet) -> Option<&mut CommandText> {
    match sheet {
        Sheet::AddCommand(d) => Some(&mut d.text),
        Sheet::EditCommand(d) => Some(&mut d.text),
        _ => None,
    }
}

/// Has the command get the secret, and forget what it had of its own by
/// that name.
pub(super) fn add_to(text: &mut CommandText, secret: &Secret) {
    text.local.values.remove(secret.name.trim());
    if !text.local.secrets.contains(&secret.id) {
        text.local.secrets.push(secret.id);
    }
}

impl App {
    /// Shows it in place of the open sheet. False when none is open.
    pub(super) fn secret_sheet(&mut self, ui: &mut Ui, s: &UiState) -> bool {
        let Some(mut d) = self.view.secret.take() else {
            return false;
        };
        let (title, confirm) = match d.was {
            Some(_) => ("Edit shared secret", "Save secret"),
            None => ("New shared secret", "Add secret"),
        };
        // A value is hard to type twice, so a stray click loses none.
        let r = dialogs::sheet(ui, "secret", 520.0, d.untouched(&s.projects), |ui| {
            dialogs::sheet_title(ui, title);
            let enter = dialogs::sheet_body(ui, |ui| {
                let enter = fields(ui, s, &mut d);
                match d.to {
                    Some(_) => commands(ui, s, &mut d),
                    None => {
                        ui.add_space(4.0);
                        widgets::small_muted(
                            ui,
                            "The command you are editing gets it. Any other command gets it only \
                             once you add it there.",
                        );
                    }
                }
                enter
            });
            let button = dialogs::button_row(ui, confirm, false, true);
            button.or(enter.then_some(true))
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => return true,
            (_, Some(true)) if d.secret.problem(&s.secrets).is_some() => d.tried = true,
            (_, Some(true)) => {
                if d.to.is_none()
                    && let Some(text) = edited(&mut self.view.sheet)
                {
                    add_to(text, &d.secret);
                }
                self.act(Action::SaveSecret(d.secret, d.to));
                return true;
            }
            _ => {}
        }
        self.view.secret = Some(d);
        true
    }
}

/// The name and the value. True once Enter was pressed in one of them.
fn fields(ui: &mut Ui, s: &UiState, d: &mut SecretDraft) -> bool {
    let muted = Palette::of(ui.ctx()).muted();
    widgets::muted(ui, "Name");
    let edit = TextEdit::singleline(&mut d.secret.name)
        .hint_text(widgets::hint("GITHUB_TOKEN"))
        .font(egui::TextStyle::Monospace)
        .desired_width(f32::INFINITY);
    let name = widgets::field(ui, edit);
    named(&name, "Name of the secret", &d.secret.name);
    if !std::mem::replace(&mut d.focused, true) {
        name.request_focus();
    }
    let problem = d.secret.name_problem(&s.secrets);
    match problem.filter(|_| d.tried || !d.secret.name.trim().is_empty()) {
        Some(why) => said_under(ui, &name, &why),
        None => {
            let called = match d.secret.name.trim() {
                "" => "GITHUB_TOKEN",
                name => name,
            };
            let help = format!(
                "The commands that get it read it as `{}`. Programs they start get it too.",
                read_as(called)
            );
            ui.add(Label::new(small_ticks(&help, muted)).wrap());
            if let Some(left) = d.left_behind(&s.projects) {
                widgets::caution(ui, &left);
            }
        }
    }
    widgets::next_label(ui, "Value");
    // Lines that are pasted stay lines, as in a key. Enter saves.
    let edit = TextEdit::multiline(&mut d.secret.value)
        .password(!d.plain)
        .return_key(None)
        .desired_rows(1)
        .desired_width(f32::INFINITY);
    let value = widgets::field(ui, edit);
    hidden(ui, &value, "Value of the secret");
    let long = d.secret.value_problem();
    if let Some(why) = long.filter(|_| d.tried || !d.secret.value.is_empty()) {
        said_under(ui, &value, why);
    }
    tick_mark::checkbox(ui, &mut d.plain, "Show the value");
    widgets::small_muted(
        ui,
        "It stays on this computer. The app's data folder and backups hold it as plain text.",
    );
    widgets::entered(ui, &name) || widgets::entered(ui, &value)
}

fn said_under(ui: &mut Ui, r: &Response, why: &str) {
    let error = widgets::error_text(ui, why);
    super::said::error_of(ui, r, &error);
}

/// The name of a box whose text is a secret: no screen reader says it, and
/// no undo brings it back once the box is gone.
pub(super) fn hidden(ui: &Ui, r: &Response, name: &str) {
    ui.ctx()
        .accesskit_node_builder(r.id, |n| n.set_label(name.to_owned()));
    if let Some(mut state) = TextEdit::load_state(ui.ctx(), r.id) {
        state.clear_undoer();
        TextEdit::store_state(ui.ctx(), r.id, state);
    }
}

/// Up to how many commands show without being asked for.
const FEW: usize = 6;

/// How many commands it takes until a search helps to find one.
const MANY: usize = 12;

/// Ticks for the commands: the ones that get it or name it, and the others
/// once they are asked for.
fn commands(ui: &mut Ui, s: &UiState, d: &mut SecretDraft) {
    let every = s.projects.iter();
    let every = every.flat_map(|p| p.commands.iter().map(move |c| (p, c)));
    let every: Vec<(&Project, &Command)> = every.filter(|(_, c)| secrets::takes(c)).collect();
    widgets::next_section(ui, "Commands that get it");
    if every.is_empty() {
        widgets::small_muted(ui, "No project has a command yet.");
        return;
    }
    widgets::small_muted(
        ui,
        "They stay on this computer. The ones whose script names it come first.",
    );
    let name = d.secret.name.trim().to_owned();
    let to = d.to.get_or_insert_default();
    // Where they are listed goes by what was saved, or a tick would move
    // its own row.
    let near = |c: &Command| secrets::has(c, d.secret.id) || named_in(&c.line, &name);
    let (near, others): (Vec<_>, Vec<_>) = every.into_iter().partition(|(_, c)| near(c));
    for (p, c) in &near {
        command(ui, s, p, c, to);
    }
    if near.is_empty() {
        let none = match name.as_str() {
            "" => "The commands whose script names it show here.".into(),
            name => format!("No script names {name} yet."),
        };
        widgets::small_muted(ui, none);
    }
    if others.is_empty() {
        return;
    }
    if others.len() > FEW && !d.every {
        ui.add_space(4.0);
        let what = widgets::plural(others.len() as u64, "other command", "other commands");
        let r = widgets::quiet(ui, &format!("Show {what}"), None);
        d.every = r.clicked();
        return;
    }
    widgets::next_label(ui, "Other commands");
    if others.len() > MANY {
        d.search.field(ui, d.secret.id, "Search commands");
    }
    let query = d.search.query();
    let mut found = others.iter();
    let found: Vec<_> = found
        .by_ref()
        .filter(|(p, c)| matches(&query, &[&c.label, &p.name, &c.line]))
        .collect();
    for (p, c) in &found {
        command(ui, s, p, c, to);
    }
    if found.is_empty() {
        widgets::small_muted(ui, "No command matches. Try other words.");
    }
}

fn command(
    ui: &mut Ui,
    s: &UiState,
    p: &Project,
    c: &Command,
    to: &mut Vec<(ProjectId, CommandId)>,
) {
    let key = (p.id, c.id);
    let mut on = to.contains(&key);
    let peers = c.remote.iter().flat_map(|r| &r.computers);
    let who: Vec<String> = peers
        .filter_map(|id| s.peer(*id).map(|v| v.peer.name.clone()))
        .collect();
    focus::keep(ui, ("gets it", key), |ui| {
        tick_mark::grouped(ui, |ui| {
            let words = format!("{} in {}", c.label, p.name);
            if tick_mark::checkbox(ui, &mut on, words).changed() {
                to.retain(|k| *k != key);
                if on {
                    to.push(key);
                }
            }
            if !who.is_empty() {
                tick_mark::choice_note(ui, format!("Runs for {} too.", name_list(&who)));
            } else if on && !crate::remote_commands::kept_here(c) {
                tick_mark::choice_note(ui, "From now on this command stays on this computer.");
            }
        });
    });
}
