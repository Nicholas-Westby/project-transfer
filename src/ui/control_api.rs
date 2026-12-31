//! The control API as the window shows it: its topic in Help, with the
//! instructions to copy for an AI assistant, and its part of Settings.

use super::help::Asked;
use super::preview_view::{small_ticks, ticks};
use super::theme::{self, Palette};
use super::tick_mark;
use super::widgets::{self, display_path, mono};
use super::{arrows, marks, said};
use crate::control::help::{Info, in_short, instructions};
use crate::core::{ControlState, UiState};
use egui::{Frame, Label, Margin, RichText, Ui};

pub(super) const SETTING: &str = "Let programs on this computer use the control API";
pub(super) const TRANSFERS: &str = "Let programs push and pull projects";

/// The instructions as Help shows them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Instructions {
    /// All of them, not the short version.
    complete: bool,
    /// The ones that show were copied since the sheet opened.
    copied: bool,
}

/// What Help says about the control API, with the instructions `d`.
pub(super) fn help(ui: &mut Ui, s: &UiState, d: &mut Instructions) -> Option<Asked> {
    let pal = Palette::of(ui.ctx());
    widgets::section(ui, "Control API");
    ui.add(
        Label::new(
            RichText::new(
                "Programs on this computer, such as scripts and AI assistants, can run the \
                 commands paired computers keep for this one and read what they print, and \
                 push, pull and compare projects where paired computers let this one. They can \
                 also manage scratchpad notes, propose commands and send notifications. They ask \
                 Project Transfer through its control API, which answers this computer only \
                 and needs a token that only you can read.",
            )
            .color(pal.ink),
        )
        .wrap(),
    );
    ui.add_space(8.0);
    let (url, file) = match &s.control {
        ControlState::On { url, file } => (url, file),
        ControlState::Off => {
            ui.label(
                RichText::new(
                    "The control API is off, so no program can use it. Turn it on in Settings.",
                )
                .color(pal.changed),
            );
            ui.add_space(6.0);
            return ui
                .button("Open Settings")
                .clicked()
                .then_some(Asked::OpenSettings);
        }
        ControlState::Failed(why) => {
            widgets::error_text(ui, why);
            return None;
        }
    };
    ui.label(ticks(
        &format!("The control API is on at `{url}`."),
        pal.ink,
    ));
    ui.add_space(12.0);
    widgets::muted(ui, "Instructions for an assistant");
    widgets::small_muted(
        ui,
        "Paste these into an AI assistant, or give them to whoever writes the program. They \
         say where the token is kept, never the token itself.",
    );
    ui.add_space(6.0);
    arrows::row(ui, |ui| {
        for (complete, words) in [(false, "Short version"), (true, "Complete version")] {
            let chosen = d.complete == complete;
            if marks::choice(ui, chosen, words).clicked() && !chosen {
                *d = Instructions {
                    complete,
                    copied: false,
                };
            }
        }
    });
    let info = Info {
        url,
        file,
        computer: &s.me.name,
    };
    let (text, about) = match d.complete {
        false => (
            in_short(&info),
            "An assistant reads the rest from the API as it needs it. That leaves it more room \
             for its work.",
        ),
        true => (
            instructions(&info),
            "Everything at once, for a program or a person that can't ask the API for the rest.",
        ),
    };
    ui.add_space(4.0);
    widgets::small_muted(ui, about);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if widgets::primary(ui, "Copy instructions").clicked() {
            ui.ctx().copy_text(text.clone());
            d.copied = true;
        }
        if d.copied {
            let r = widgets::small_muted(ui, "Copied.");
            said::polite(ui, &r);
        }
    });
    ui.add_space(8.0);
    Frame::new()
        .fill(pal.field)
        .corner_radius(theme::form(ui.ctx()).radius)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(Label::new(mono(&text).color(pal.ink)).wrap());
        });
    None
}

/// The part of Settings that turns the control API on and off, and says
/// where it is, and whether it pushes and pulls projects for a program.
/// `reveal` scrolls to it and puts the keyboard on its box, for a sheet
/// opened to show it: the sheet would otherwise give the keyboard to its
/// first control, at the top, and scroll back up to it.
pub(super) fn settings(
    ui: &mut Ui,
    s: &UiState,
    on: &mut bool,
    transfers: &mut bool,
    reveal: bool,
) {
    let pal = Palette::of(ui.ctx());
    let title = super::settings::section(ui, "Control API");
    if reveal {
        title.scroll_to_me(Some(egui::Align::Min));
    }
    let r = tick_mark::explained(
        ui,
        on,
        SETTING,
        "Scripts and AI assistants on this computer can then run the commands paired \
         computers keep for it, read and edit scratchpad notes, propose commands and send \
         notifications. Help has instructions to give them.",
    );
    if reveal {
        r.request_focus();
    }
    match &s.control {
        ControlState::On { url, file } => {
            let where_ = format!(
                "It answers at `{url}`, for this computer only. Its token is in `{}`, and \
                 is a new one each time Project Transfer starts.",
                display_path(file)
            );
            let where_ = Label::new(small_ticks(&where_, pal.muted())).wrap();
            tick_mark::under(ui, |ui| ui.add(where_));
        }
        ControlState::Failed(why) => {
            tick_mark::under(ui, |ui| widgets::error_text(ui, why));
        }
        ControlState::Off => {}
    }
    ui.add_space(8.0);
    tick_mark::explained(
        ui,
        transfers,
        TRANSFERS,
        "A program can then push a project to a paired computer, pull one from it or compare \
         the two copies, wherever that computer lets this one, and run Pull files. Nobody \
         looks such a transfer over first: the folders on the computer it goes to end up like \
         the ones it comes from, and what differs there is replaced or removed. Turning this \
         off stops one that is under way too.",
    );
}

pub(super) fn timeout(value: &str) -> Option<crate::model::RemoteTimeout> {
    value.trim().parse::<u16>().ok()?.try_into().ok()
}

pub(super) fn remote_timeout(ui: &mut Ui, minutes: &mut String) {
    super::settings::section(ui, "Remote commands");
    let r = ui
        .horizontal_wrapped(|ui| {
            widgets::muted(ui, "Timeout");
            let r = widgets::field(ui, egui::TextEdit::singleline(minutes).desired_width(62.));
            super::command_fields::named(&r, "Timeout in minutes", minutes);
            ui.label("minutes");
            r
        })
        .inner;
    if timeout(minutes).is_none() {
        let error = widgets::error_text(ui, "Enter a whole number from 1 to 60 minutes.");
        super::said::error_of(ui, &r, &error);
    }
    widgets::small_muted(
        ui,
        "How long you have to approve an incoming request. Programs here also use this limit for the whole remote run unless they specify a timeout. The default is 10 minutes.",
    );
}
