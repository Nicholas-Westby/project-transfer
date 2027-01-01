//! The sheet a command opens before it runs, when it has to: to show text
//! that is new or changed on this computer, and to ask for the values of
//! its inputs. It always shows the text as it is now and says so when that
//! changed while it was open; the run carries the hash of what it showed,
//! so text that changes after the click is refused rather than run unseen.

use super::command_editor::{DESCRIPTION_HEIGHT, SCRIPT_HEIGHT};
use super::commands_view::os_name;
use super::input_files::Chooser;
use super::input_values::{Judge, Values};
use super::theme::{self, Palette};
use super::widgets::mono;
use super::{App, Sheet, dialogs};
use crate::command_inputs;
use crate::commands::{command_hash, must_confirm, needs_confirmation};
use crate::core::UiState;
use crate::model::{Command, CommandId, Os, ProjectId};
use egui::{Color32, Frame, Label, Margin, RichText, ScrollArea, Ui};

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub project: ProjectId,
    pub id: CommandId,
    /// The hash of the text when the sheet opened.
    pub opened: String,
    /// What has been typed for its inputs.
    pub values: Values,
}

impl Draft {
    pub fn of(project: ProjectId, c: &Command) -> Draft {
        Draft {
            project,
            id: c.id,
            opened: command_hash(c),
            values: Values::default(),
        }
    }
}

/// Whether running `c` goes through the sheet: its text needs a check, or
/// it asks for values.
pub fn needed(c: &Command) -> bool {
    must_confirm(c) || !command_inputs::inputs(&c.line).is_empty()
}

impl App {
    pub(super) fn run_command_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        // Deleted meanwhile, here or by a transfer: nothing is left to run.
        let Some(c) = s
            .project(d.project)
            .and_then(|p| p.commands.iter().find(|c| c.id == d.id && !c.deleted))
            .cloned()
        else {
            self.view.sheet = Sheet::None;
            return;
        };
        // Where it runs, for a path to be followed on disk as the run will.
        let folder = s.project(d.project).and_then(|p| {
            let primary = p.folders.iter().find(|f| f.id == p.primary);
            primary.and_then(|f| f.local_path.clone())
        });
        let judge = Judge::Here(folder.as_deref());
        let chooser = Chooser {
            picker: &*self.picker,
            previews: &s.previews,
        };
        let check = must_confirm(&c);
        // Typed values aren't lost to a stray click outside or Escape.
        let blank = d.values.blank();
        let r = dialogs::sheet(ui, "run_command", 520.0, blank, |ui| {
            let title = match check {
                true => format!("Run {}?", c.label),
                false => format!("Run {}", c.label),
            };
            dialogs::sheet_title(ui, &title);
            dialogs::sheet_body(ui, |ui| {
                if !c.description.is_empty() {
                    description(ui, &c.description);
                }
                if command_hash(&c) != d.opened {
                    let changed = Palette::of(ui.ctx()).changed;
                    ui.label(
                        RichText::new(
                            "The command changed while this was open, so check it again \
                             before you run it.",
                        )
                        .color(changed),
                    );
                    ui.add_space(6.0);
                }
                match check {
                    true => text_to_check(ui, &c),
                    false => script(ui, &c.line, Palette::of(ui.ctx()).muted()),
                }
                // Drawn from the text as it is now, which is the text that
                // runs, and held to the types it has now.
                d.values
                    .boxes(ui, &c.line, &c.input_types, judge, chooser, &[]);
            });
            dialogs::button_row(ui, &format!("Run {}", c.label), false, true)
        });
        match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => self.view.sheet = Sheet::None,
            (_, Some(true)) => match d.values.to_run(&c.line, &c.input_types, judge) {
                Some((values, files)) => {
                    self.view.sheet = Sheet::None;
                    let shown = Some(command_hash(&c));
                    self.run_now(d.project, d.id, shown, values, files);
                }
                // A value doesn't fit: the sheet stays open and says which.
                None => self.view.sheet = Sheet::RunCommand(d),
            },
            _ => self.view.sheet = Sheet::RunCommand(d),
        }
    }
}

/// What the command is for, scrolling past a few lines.
pub(super) fn description(ui: &mut Ui, text: &str) {
    let muted = Palette::of(ui.ctx()).muted();
    super::scroll::text(
        ui,
        "description",
        "Description",
        ScrollArea::vertical()
            .max_height(DESCRIPTION_HEIGHT)
            .auto_shrink([false, true]),
        |ui| ui.add(Label::new(RichText::new(text).color(muted)).wrap()),
    );
    ui.add_space(6.0);
}

/// Why the text is shown, the text in full, and a warning when it was
/// written for another system.
fn text_to_check(ui: &mut Ui, c: &Command) {
    let pal = Palette::of(ui.ctx());
    ui.label(RichText::new(why_shown(c)).color(pal.ink));
    ui.add_space(6.0);
    Frame::new()
        .fill(pal.field)
        .corner_radius(theme::form(ui.ctx()).radius)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            script(ui, &c.line, pal.ink);
        });
    if c.created_on != Os::current() {
        ui.add_space(6.0);
        let made = os_name(c.created_on);
        ui.label(
            RichText::new(format!(
                "This command was created on {made}. Commands from {made} rarely work on {}.",
                os_name(Os::current())
            ))
            .color(pal.changed),
        );
    }
}

/// A text that its user may not have seen comes before their own wish to
/// see each run: a transfer can bring it, and it looks like any other.
fn why_shown(c: &Command) -> &'static str {
    match c.confirm && !needs_confirmation(c) {
        true => "You chose to confirm each run of this command. It runs this:",
        false => {
            "This command is new on this computer or changed since it last ran here. Check \
             that you trust it before it runs:"
        }
    }
}

/// The command's text in full, scrolling once it is taller than the box
/// it was written in, so the Run button stays on the window.
pub(super) fn script(ui: &mut Ui, line: &str, color: Color32) {
    super::scroll::text(
        ui,
        "script",
        "Command text",
        ScrollArea::vertical()
            .max_height(SCRIPT_HEIGHT)
            .auto_shrink([false, true]),
        |ui| ui.add(Label::new(mono(line).color(color)).wrap()),
    );
}
