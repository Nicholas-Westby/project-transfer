//! The approval belongs to one incoming request. A key held down or a
//! click meant for another sheet must never approve the next one.
use super::file_preview::{self, Card, Known, Opened};
use super::proposal::{parts, text};
use super::theme::Palette;
use super::{App, chain_view, dialogs, tick_mark, widgets};
use crate::core::{Action, Approval, Given, Supplied, SuppliedFile, UiState};

use crate::pictures::still::By;
use crate::proposals::fold::Reader;
use crate::remote_commands::{self, PULL_FILES, PUSH_FILES};
use crate::run_files::Previews;
use egui::{Galley, Label, TextStyle, Ui};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The room over the line that says how long there is.
const OVER: f32 = 4.0;

pub(super) struct Shown {
    id: uuid::Uuid,
    since: Option<f64>,
    reveal: bool,
    /// The files that show in place.
    opened: Opened,
}

impl App {
    pub(super) fn approvals(&mut self, ui: &mut Ui, s: &UiState) {
        let Some(ask) = s
            .approvals
            .iter()
            .find(|a| !self.view.later.contains(&a.id))
        else {
            self.view.approval = None;
            return;
        };
        if self.view.approval.as_ref().is_none_or(|a| a.id != ask.id) {
            self.view.approval = Some(Shown {
                id: ask.id,
                since: None,
                reveal: false,
                opened: Opened::default(),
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
            // Under what scrolls, so that it is in sight however much that
            // shows.
            let expires = expires(ui, ask);
            let foot = OVER + expires.size().y + ui.spacing().item_spacing.y;
            dialogs::sheet_body_over(ui, foot, |ui| {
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
                        format!("One step of the chain {chain}. Denying it stops the chain."),
                    );
                }
                review(ui, ask, shown, &s.previews);
            });
            ui.add_space(OVER);
            ui.label(expires);
            ui.add_space(12.);
            dialogs::right_row(ui, |ui| {
                if ui.button("Decide later").clicked() {
                    self.view.later.insert(ask.id);
                    return None;
                }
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

/// What an approval covers and how long there is for it, laid out.
fn expires(ui: &Ui, ask: &Approval) -> Arc<Galley> {
    let left = ask.expires.saturating_duration_since(Instant::now());
    ui.ctx().request_repaint_after(Duration::from_secs(1));
    let left = left.as_secs();
    // Of a request that is no chain, "Approve once" says it all.
    let scope = match ask.chain {
        Some(_) => "Approval covers every step and retry in this run. ",
        None => "",
    };
    ui.painter().layout(
        format!("{scope}Expires in {}:{:02}.", left / 60, left % 60),
        TextStyle::Small.resolve(ui.style()),
        Palette::of(ui.ctx()).muted(),
        ui.available_width(),
    )
}

fn review(ui: &mut Ui, ask: &Approval, shown: &mut Shown, previews: &Previews) {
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
        Some(remote_commands::ENVIRONMENT) => {
            if c.description.is_empty() {
                widgets::muted(ui, remote_commands::ENVIRONMENT_DESCRIPTION);
            }
            widgets::caution(ui, super::grant_words::ENVIRONMENT_GIVES);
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
            &mut |ui, n, r, c| chain_view::step(ui, n, r, c, chain_view::On::here()),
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
        // Nothing of a file is read before that: it comes from another
        // computer.
        tick_mark::checkbox(ui, &mut shown.reveal, "Show input values and files");
        if shown.reveal {
            let mut files = Files {
                previews,
                opened: &mut shown.opened,
                alone: ask.files().count() == 1,
                next: 0,
            };
            for input in &ask.supplied {
                given(ui, input, &mut files);
            }
        }
    }
}

/// The files of a request as they are listed, one input after the other.
struct Files<'a> {
    previews: &'a Previews,
    opened: &'a mut Opened,
    /// There is only one in the whole request.
    alone: bool,
    /// The number of the next one.
    next: usize,
}

/// "Laptop supplies 3 inputs, with 2 files."
fn supplies(ask: &Approval) -> String {
    let with = match ask.files().count() {
        0 => String::new(),
        n => format!(", with {}", widgets::plural(n as u64, "file", "files")),
    };
    let inputs = widgets::plural(ask.supplied.len() as u64, "input", "inputs");
    format!("{} supplies {inputs}{with}.", ask.computer)
}

/// What the other computer supplies for one input, in a frame that is
/// headed by it: a value with several lines could otherwise pass for
/// another input and what that is given.
fn given(ui: &mut Ui, input: &Supplied, files: &mut Files) {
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
            ui.add_space(4.0);
            for (n, file) in all.iter().enumerate() {
                if n > 0 {
                    ui.add_space(6.0);
                }
                files.show(ui, &input.name, file);
            }
        }
    });
}

impl Files<'_> {
    /// The next one, which came for the input called `of`.
    fn show(&mut self, ui: &mut Ui, of: &str, file: &SuppliedFile) {
        let n = self.next;
        self.next += 1;
        let theirs = (&*file.path, By::Other);
        let known = Known::of(ui, self.previews, theirs, n, self.opened);
        if self.alone {
            self.opened.alone(&known);
        }
        let card = Card {
            name: &file.name,
            of,
            size: Some(file.size),
            place: None,
            path: None,
            known,
        };
        file_preview::card(ui, n, &card, self.opened);
    }
}
