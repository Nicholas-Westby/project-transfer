//! The row of one step in a chain's editor: what it does, how often, and
//! the buttons that move it. What the app does itself is told in words
//! where a command shows its script.

use super::{Path, Rows, controls};
use crate::chain::{BuiltIn, Does, Step, Task, gone_title, member};
use crate::ui::chain_choices::{limits, repeat};
use crate::ui::chain_pick::{pick, wide};
use crate::ui::theme::Palette;
use crate::ui::tips::Tips as _;
use crate::ui::{command_fields, rows, said, tick_mark, widgets};
use egui::Ui;

pub(super) fn step(
    ui: &mut Ui,
    rows: &mut Rows,
    s: &mut Step,
    at: &Path,
    (number, tag): (&str, &str),
) {
    let from = rows.from;
    let found = s.command.command();
    let found = found.and_then(|which| member(from.all, from.p, which));
    let label = match (&s.command, found) {
        (Does::BuiltIn(b), _) => b.title(),
        (_, Some(found)) => found.title(),
        (Does::Command(which), None) => gone_title(from.all, from.p, *which),
    };
    // Room for some of what it runs beside its name. Whose it is matters
    // more than that, so one of another project gets more.
    let share = match found {
        Some(found) if found.elsewhere => 0.8,
        Some(_) => 0.65,
        None => 1.0,
    };
    // The name of a built-in one ends with the computer it is with, so it
    // has the room for all of it before the buttons do.
    let least = match &s.command {
        Does::BuiltIn(_) => {
            let badge = widgets::text_width(ui, number) + 30.0;
            (badge + wide(ui, &label)).min(ui.available_width())
        }
        Does::Command(_) => 205.0,
    };
    let muted = Palette::of(ui.ctx()).muted();
    let row = rows::Ends::new(ui, ("chain step", at)).least(least);
    let (picked, ()) = row.truncate().show(
        ui,
        |ui| {
            widgets::badge(ui, number);
            let (_, picked) = ui
                .scope(|ui| {
                    ui.set_max_width(ui.available_width() * share);
                    pick(ui, from, Some(&s.command), &label, tag)
                })
                .inner;
            if let Some(f) = found {
                let line = f.command.line.lines().next().unwrap_or_default();
                ui.label(widgets::small_mono(line).color(muted))
                    .tip(widgets::mono(&f.command.line));
            }
            picked
        },
        |ui| {
            repeat(ui, &mut s.repeat, tag);
            controls(ui, rows, at, tag);
        },
    );
    // Of a push or a pull the box under it tells.
    if let Some(b) = s.command.built_in().filter(|b| !b.task.copies()) {
        widgets::small_muted(ui, b.about());
    }
    limits(ui, &mut s.repeat, tag, at, rows.limits);
    if let Some(n) = found.and_then(|f| f.command.minimum_s) {
        widgets::small_muted(ui, command_fields::step_rate(n));
    }
    if let Does::BuiltIn(b) = &mut s.command {
        replaces(ui, b, tag);
    }
    let missing = s.command.built_in().is_none() && found.is_none();
    let about = match missing {
        true => Some("Choose another command for this step, or remove it.".into()),
        false => (rows.about)(&s.command),
    };
    if let Some(about) = about {
        widgets::caution(ui, &about);
    }
    if let Some(does) = picked {
        s.command = does;
    }
}

/// Whether a push or a pull goes over what the computer that receives it
/// changed itself. In a transfer its user would see such files first, and
/// here nobody does.
fn replaces(ui: &mut Ui, b: &mut BuiltIn, tag: &str) {
    let x = b.with.as_ref().map_or("that computer", |w| &w.name);
    let (text, stays, goes) = match b.task {
        Task::PushFiles => (
            format!("Replace changes made on {x}"),
            format!("If {x} has changes of its own, the step copies nothing and fails."),
            format!(
                "Files changed, added or removed on {x} become like the ones here without asking."
            ),
        ),
        Task::PullFiles => (
            "Replace changes made on this computer".into(),
            "If this computer has changes of its own, the step copies nothing and fails.".into(),
            format!(
                "Files changed, added or removed here become like the ones on {x} without asking."
            ),
        ),
        _ => return,
    };
    tick_mark::grouped(ui, |ui| {
        let r = tick_mark::checkbox(ui, &mut b.over, &text);
        said::checkbox(&r, b.over, &format!("{text} for {tag}"));
        tick_mark::choice_note(ui, if b.over { goes } else { stays });
    });
}
