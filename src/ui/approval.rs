//! The approval belongs to one incoming request. A key held down or a
//! click meant for another sheet must never approve the next one.
use super::proposal::{parts, text};
use super::{App, chain_view, dialogs, tick_mark, widgets};
use crate::core::{Action, Approval, Given, Supplied, UiState};
use crate::model::Os;
use crate::proposals::fold::Reader;
use crate::remote_commands::{self, PULL_FILES, PUSH_FILES};
use crate::units;
use egui::{Label, Ui};
use std::time::Duration;

pub(super) struct Shown {
    id: uuid::Uuid,
    since: Option<f64>,
    reveal: bool,
}

impl App {
    pub(super) fn approvals(&mut self, ui: &mut Ui, s: &UiState) {
        let Some(ask) = s.approvals.first() else {
            self.view.approval = None;
            return;
        };
        if self.view.approval.as_ref().is_none_or(|a| a.id != ask.id) {
            self.view.approval = Some(Shown {
                id: ask.id,
                since: None,
                reveal: false,
            });
        }
        let shown = self.view.approval.as_mut().unwrap();
        // The click that brings a background window forward must never
        // approve a command. Start the full second again on each return.
        let mut ready = false;
        if dialogs::in_front(ui) {
            let now = ui.input(|i| i.time);
            let remaining = 1.0 - (now - *shown.since.get_or_insert(now));
            ready = remaining <= 0.;
            if !ready {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(remaining));
            }
        } else {
            shown.since = None;
            shown.reveal = false;
        }
        let r = dialogs::sheet(ui, ("approval", ask.id), 540., true, |ui| {
            dialogs::sheet_title_unasked(ui, "Approve remote request?");
            dialogs::sheet_body(ui, |ui| {
                ui.label(format!(
                    "{} requests “{}” in “{}”.",
                    ask.computer, ask.command.label, ask.name
                ));
                let between = remote_commands::builtin(&ask.command)
                    .and_then(|kind| remote_commands::Between::of(kind, true));
                if let Some(between) = between {
                    ui.add(Label::new(between.said(&ask.computer)).wrap());
                }
                if let Some(chain) = &ask.step_of {
                    widgets::small_muted(
                        ui,
                        format!("One step of the chain “{chain}”. Denying it stops the chain."),
                    );
                }
                review(ui, ask, &mut shown.reveal);
                ui.add_space(8.);
                let left = ask
                    .expires
                    .saturating_duration_since(std::time::Instant::now())
                    .as_secs();
                // Of a request that is no chain, "Approve once" says it all.
                let scope = match ask.chain {
                    Some(_) => "Approval covers every step and retry in this run. ",
                    None => "",
                };
                widgets::small_muted(
                    ui,
                    format!("{scope}Expires in {}:{:02}.", left / 60, left % 60),
                );
                ui.ctx().request_repaint_after(Duration::from_secs(1));
            });
            ui.add_space(12.);
            dialogs::right_row(ui, |ui| {
                if ui.button("Deny").clicked() {
                    return Some(false);
                }
                let allow = ui.add_enabled_ui(ready, |ui| widgets::primary(ui, "Approve once"));
                allow.inner.clicked().then_some(true)
            })
            .inner
        });
        if let Some(allow) = r.inner.or(r.dismissed.then_some(false)) {
            self.act(Action::AnswerRun(ask.id, allow));
        }
    }
}

fn review(ui: &mut Ui, ask: &Approval, reveal: &mut bool) {
    let c = &ask.command;
    if !c.description.is_empty() {
        widgets::muted(ui, &c.description);
    }
    let builtin = remote_commands::builtin(c);
    match builtin {
        Some(remote_commands::COMPARE_PROJECT) => {
            widgets::caution(
                ui,
                "This comparison shares relative paths and fingerprints of included files. Fingerprints can reveal predictable contents.",
            );
        }
        Some(remote_commands::TRANSFER_STATUS) => {
            widgets::muted(ui, remote_commands::STATUS_DESCRIPTION);
        }
        Some(PUSH_FILES) => {
            widgets::caution(
                ui,
                "This push can replace or delete files in these folders.",
            );
        }
        Some(PULL_FILES) => {
            widgets::caution(ui, "This pull can read all files in these folders.");
        }
        _ => {
            widgets::muted(ui, "Runs here and sends output to the requesting computer.");
        }
    }
    for path in &ask.folders {
        ui.label(widgets::mono(path.display().to_string()));
    }
    if let Some(chain) = &ask.chain {
        chain_view::list(
            ui,
            &chain.steps,
            "",
            &mut |ui, n, r, c| chain_view::step(ui, n, r, c, Os::current()),
            &|ui, name| {
                ui.strong(name);
            },
        );
    } else if builtin.is_none() {
        text::script(ui, &text::folded(ui, &c.line, Reader::Shell));
    }
    if !ask.supplied.is_empty() {
        ui.add_space(8.);
        widgets::muted(ui, supplies(ask));
        tick_mark::checkbox(ui, reveal, "Show input values and file names");
        if *reveal {
            for input in &ask.supplied {
                given(ui, input);
            }
        }
    }
}

/// "Laptop supplies 3 inputs, with 2 files."
fn supplies(ask: &Approval) -> String {
    let files = ask.supplied.iter().map(|input| match &input.given {
        Given::Files(all) => all.len(),
        Given::Value(_) => 0,
    });
    let with = match files.sum::<usize>() {
        0 => String::new(),
        n => format!(", with {}", widgets::plural(n as u64, "file", "files")),
    };
    let inputs = widgets::plural(ask.supplied.len() as u64, "input", "inputs");
    format!("{} supplies {inputs}{with}.", ask.computer)
}

/// What the other computer supplies for one input, in a frame that is
/// headed by it: a value with several lines could otherwise pass for
/// another input and what that is given.
fn given(ui: &mut Ui, input: &Supplied) {
    let nothing = match &input.given {
        Given::Value(value) => value.is_empty().then_some("left empty"),
        Given::Files(all) => all.is_empty().then_some("no files"),
    };
    if let Some(nothing) = nothing {
        widgets::small_muted(ui, format!("{}: {nothing}", input.name));
        return;
    }
    parts::theirs(ui, &input.name, |ui| match &input.given {
        Given::Value(value) => text::words(ui, &text::folded(ui, value, Reader::Person)),
        Given::Files(all) => {
            for (name, bytes) in all {
                let file = format!("{name} · {}", units::size(*bytes));
                text::words(ui, &text::folded(ui, &file, Reader::Person));
            }
        }
    });
}
