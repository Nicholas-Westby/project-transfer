//! The boxes every command sheet has: the label, the description and the
//! command itself, with how the command runs and what it asks for.

use super::input_picker::typed_inputs;
use super::preview_view::small_ticks;
use super::theme::Palette;
use super::tick_mark::{self, choice_note, grouped};
use super::{marks, menu, said, tour, widgets};
use crate::command_inputs::PREFIX;
use crate::command_text::{CommandText, MAX_COMMAND_DESCRIPTION_CHARS, name_problem};
use crate::input_types::CustomType;
use crate::proposals::{MAX_LABEL_CHARS, long_label};
use egui::{Label, Response, ScrollArea, TextEdit, Ui, WidgetInfo};
use std::num::NonZeroU32;

/// The most the command box grows to before it scrolls, so a long script
/// leaves the sheet's buttons on the window.
pub(super) const SCRIPT_HEIGHT: f32 = 150.0;

/// About three lines. A longer description scrolls, for the same reason.
pub(super) const DESCRIPTION_HEIGHT: f32 = 64.0;

const DESCRIBE: &str = "Description (optional)";

/// What a script calls a value saved here. PowerShell also reads it without
/// `env:`, but only once it has a value.
const SAVED: &str = if cfg!(windows) {
    "$env:CONFIG_SERVER"
} else {
    "$CONFIG_SERVER"
};

const STAYS: &str = "A command with a saved value or a hidden script stays on this computer: \
    transfers don't send it, and they delete the copies other computers have.";

/// The box for the name of a command or a chain, called `caption`, with
/// `example` in it while it is empty. Too long a name is held up under the
/// box; `was`, the name it has already, stays however long it is, and the
/// box says what other computers make of it.
pub(super) fn name_box(
    ui: &mut Ui,
    (caption, example): (&str, &str),
    name: &mut String,
    was: Option<&str>,
) {
    widgets::muted(ui, caption);
    let edit = TextEdit::singleline(name)
        .hint_text(widgets::hint(example))
        .desired_width(f32::INFINITY);
    let r = widgets::field(ui, edit);
    named(&r, caption, name);
    if let Some(why) = name_problem(name, was) {
        let error = widgets::error_text(ui, &why);
        said::error_of(ui, &r, &error);
    } else if long_label(name).is_some() {
        let cut = format!(
            "Other computers show only the first {MAX_LABEL_CHARS} characters of this name."
        );
        said::described(&r, &cut);
        widgets::small_muted(ui, cut);
    }
}

/// The label, description and command boxes, and where and how the
/// command runs. `was` is the label it has already. `for_others` when
/// another computer can run it here, by a tick on this sheet or in another
/// project that has the script: a click there runs it on this computer,
/// not on that one. `custom` are the types made in Settings, which an
/// input can be held to.
pub(super) fn command_fields(
    ui: &mut Ui,
    text: &mut CommandText,
    was: Option<&str>,
    for_others: bool,
    custom: &[CustomType],
) {
    name_box(ui, ("Label", "Install and build"), &mut text.label, was);
    description_box(
        ui,
        &mut text.description,
        "Installs the packages, then builds the app",
    );
    widgets::next_label(ui, "Command");
    let r = super::scroll::show(
        ui,
        ScrollArea::vertical()
            .id_salt("command box")
            .max_height(SCRIPT_HEIGHT)
            .auto_shrink([false, true]),
        |ui| {
            widgets::field(
                ui,
                TextEdit::multiline(&mut text.line)
                    .font(egui::TextStyle::Monospace)
                    // Two lines, to show that the box takes a script.
                    .hint_text(widgets::hint("npm install\nnpm run build").monospace())
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            )
        },
    )
    .inner;
    named(&r, "Command", &text.line);
    tour::mark(ui, tour::Target::Script, &r);
    let shell = if cfg!(windows) {
        "PowerShell"
    } else {
        "your login shell"
    };
    let place = match for_others {
        true => " on this computer, also when a computer ticked for it asks",
        false => ", only on the computer where you run it",
    };
    widgets::small_muted(
        ui,
        format!(
            "Runs with {shell} in the primary folder{place}. Press Enter for another line: all \
             the lines run as one script."
        ),
    );
    // How to make the command ask for a value when it runs, then what it
    // asks for as the text stands.
    let muted = Palette::of(ui.ctx()).muted();
    let help = format!(
        "To ask for a value each time it runs, use a variable that starts with `{PREFIX}`, \
         such as `\"${PREFIX}RELEASE_NOTES\"`."
    );
    let help = ui.add(Label::new(small_ticks(&help, muted)).wrap());
    tour::mark(ui, tour::Target::Inputs, &help);
    typed_inputs(ui, text, custom);
}

/// The values this computer keeps for the script, how often it may start and
/// whether other computers can read it.
pub(super) fn local_settings(ui: &mut Ui, text: &mut CommandText) {
    let muted = Palette::of(ui.ctx()).muted();
    let help = format!(
        "For a value saved with this project, use a variable that starts with `CONFIG_`, such \
         as `\"{SAVED}\"`."
    );
    ui.add(Label::new(small_ticks(&help, muted)).wrap());
    let mut saves = false;
    for input in crate::command_inputs::configuration(&text.line) {
        saves = true;
        let name = &input.var;
        let value = text.local.values.entry(name.clone()).or_default();
        widgets::next_label(ui, name);
        let r = widgets::field(
            ui,
            TextEdit::singleline(value)
                .password(true)
                .desired_width(f32::INFINITY),
        );
        ui.ctx()
            .accesskit_node_builder(r.id, |n| n.set_label(format!("{name} saved value")));
        if let Some(mut state) = TextEdit::load_state(ui.ctx(), r.id) {
            state.clear_undoer();
            TextEdit::store_state(ui.ctx(), r.id, state);
        }
    }
    if saves {
        widgets::small_muted(
            ui,
            "Saved values stay here. Settings and backups store them as plain text.",
        );
    }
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
}

pub(super) const CHAIN_RATE: &str =
    "Applies to starts of this whole chain. Its steps keep their own limits.";

pub(super) fn rate_limit(ui: &mut Ui, minimum: &mut Option<NonZeroU32>, what: &str) {
    const OPTIONS: &[u32] = &[
        0, 1, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 21600, 86400,
    ];
    let current = minimum.map_or(0, NonZeroU32::get);
    let label = match *minimum {
        Some(n) => format!("Rate limit · {}", rate(n)),
        None => "Rate limit · Off".to_owned(),
    };
    let button = widgets::dropdown(ui, egui::RichText::new(label), true);
    let at = OPTIONS.iter().position(|&n| n == current).unwrap_or(0);
    menu::under(&button, "Rate limit").start(at).show(|ui| {
        let height = menu::room(ui, &button).y.min(360.);
        menu::list(ui, height, |ui| {
            for &s in OPTIONS {
                let value = NonZeroU32::new(s);
                let words = value.map_or_else(|| "Off".to_string(), rate);
                if marks::choice(ui, current == s, &words).clicked() {
                    *minimum = value;
                }
            }
        });
    });
    if minimum.is_some() {
        widgets::small_muted(
            ui,
            format!(
                "{what} All requests share the limit for this project on this computer. \
                 Quitting resets the timer."
            ),
        );
    }
}

/// What a step of a chain says of its command's rate limit.
pub(super) fn step_rate(minimum: NonZeroU32) -> String {
    format!(
        "Rate limit · {}. Trying sooner ends the chain.",
        rate(minimum)
    )
}

pub(super) fn rate(minimum: NonZeroU32) -> String {
    let n = minimum.get();
    let gap = match n {
        1 => "second".into(),
        60 => "minute".into(),
        3600 => "hour".into(),
        86400 => "day".into(),
        _ if n.is_multiple_of(3600) => format!("{} hours", n / 3600),
        _ if n.is_multiple_of(60) => format!("{} minutes", n / 60),
        _ => crate::chain::seconds(n),
    };
    format!("Once every {gap}")
}

/// The box for what a command or a chain is for, with an example of it.
pub(super) fn description_box(ui: &mut Ui, text: &mut String, example: &str) {
    // Not "Description", which names the project's own box behind the sheet.
    widgets::next_label(ui, DESCRIBE);
    let r = super::scroll::show(
        ui,
        ScrollArea::vertical()
            .id_salt("description box")
            .max_height(DESCRIPTION_HEIGHT)
            .auto_shrink([false, true]),
        |ui| {
            widgets::field(
                ui,
                TextEdit::multiline(text)
                    .hint_text(widgets::hint(example))
                    .char_limit(MAX_COMMAND_DESCRIPTION_CHARS)
                    .desired_rows(1)
                    .desired_width(f32::INFINITY),
            )
        },
    )
    .inner;
    named(&r, DESCRIBE, text);
}

/// Screen readers, and the tests, find a box by the caption over it.
pub(super) fn named(r: &Response, name: &str, text: &str) {
    r.widget_info(|| {
        let mut info = WidgetInfo::text_edit(true, text, text, "");
        info.label = Some(name.into());
        info
    });
}
