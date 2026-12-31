//! What else a proposed command comes with, as its sheet says it: the
//! approval each run needs, how often it may run, what of it other
//! computers read and the group its row goes in. And the choice of that
//! group while its user revises it.

use super::super::theme::Palette;
use super::super::{command_fields, marks, menu, said, widgets};
use super::item::Asked;
use super::parts::{fact, part};
use crate::command_text::CommandText;
use crate::model::groups::CommandOrder;
use crate::model::{Command, ProjectId, outline};
use crate::proposals::{Item, Shown, group_here, tidy_label};
use crate::{remote_commands, secrets};
use egui::{Label, RichText, Ui};
use std::num::NonZeroU32;

const LOOSE: &str = "Ungrouped";

/// What an item asks for besides its text, over that text, which can be
/// long. For a change to `now`, only what it changes, and how often it may
/// start either way: a run that is refused for that is the first its user
/// would hear of it.
pub fn facts(ui: &mut Ui, a: &Asked, item: &Item, now: Option<&Command>, shown: &Shown) {
    let (before, after) = (shown.before.as_ref(), &shown.after);
    if item.options.approval && !now.is_some_and(remote_commands::gated) {
        let was = now.map(|_| "not needed");
        part(ui, "Approval", was, "you approve each run");
    }
    // In small letters, as all that stands in this list.
    let rate = |n: Option<NonZeroU32>| match n {
        Some(n) => command_fields::rate(n).replacen('O', "o", 1),
        None => "none".to_string(),
    };
    let was = before.map(|b| rate(b.minimum_s));
    part(ui, "Rate limit", was.as_deref(), &rate(after.minimum_s));
    if after.local.hidden && !before.is_some_and(|b| b.local.hidden) {
        let was = before.map(|_| "other computers can read it");
        part(ui, "Script", was, "hidden from other computers");
    }
    if !item.options.group.is_empty() {
        let order = a.s.me.command_order.get(&item.project);
        let groups = order.map_or(&[][..], |o| &o.groups);
        let (way, new) = group_here(groups, &item.options.group);
        let after = if new { ", which is new" } else { "" };
        fact(ui, "Group", &format!("{}{after}", tidy_label(&way)), false);
    }
}

/// How a new command, or a new chain, runs for the computer that proposes
/// it. It is only a caution where nobody here is asked first.
pub fn runs(ui: &mut Ui, a: &Asked, item: &Item, chain: bool) {
    let from = a.from_name;
    let kept = "It stays on this computer: transfers don't send it.";
    let what = if chain { "chain" } else { "command" };
    let reads = match chain {
        true => format!(" {from} can see visible scripts and read all output."),
        false => String::new(),
    };
    let (asks, o) = (format!("{from} or a program on it"), &item.options);
    let quiet = match (o.no_direct, o.approval) {
        (true, _) if chain => format!("As proposed, only you can run this chain. {kept}"),
        (true, _) => format!(
            "As proposed, {from} can't run this command by itself, only through a chain that \
             runs it. {kept}"
        ),
        (_, true) => format!(
            "As proposed, {asks} can ask to run this {what} on this computer, and you approve \
             each run.{reads} {kept}"
        ),
        _ => {
            let runs = format!("this {what} runs on this computer whenever {asks} asks.");
            widgets::caution(ui, &format!("As proposed, {runs}{reads} {kept}"));
            return;
        }
    };
    let ink = Palette::of(ui.ctx()).ink;
    ui.add(Label::new(RichText::new(quiet).color(ink)).wrap());
}

/// Who a new command runs for, as proposed.
pub fn runs_for(ui: &mut Ui, from: &str, item: &Item, chain: bool) {
    let who = match (item.options.no_direct, chain) {
        (true, true) => "only you".to_string(),
        (true, false) => format!("{from}, only as a step of a chain"),
        _ => from.to_string(),
    };
    fact(ui, "Runs for", &who, false);
}

/// That a script names shared secrets it doesn't get: only this computer's
/// user adds one, and the program that wrote it can't tell.
pub fn secrets_left_out(ui: &mut Ui, a: &Asked, text: &CommandText) {
    let left = |s: &&secrets::Secret| {
        !text.local.secrets.contains(&s.id) && secrets::named_in(&text.line, &s.name)
    };
    let names: Vec<String> =
        a.s.secrets
            .iter()
            .filter(left)
            .map(|s| s.name.clone())
            .collect();
    let (them, are) = match names.len() {
        0 => return,
        1 => ("it", "a shared secret"),
        _ => ("them", "shared secrets"),
    };
    widgets::caution(
        ui,
        &format!(
            "The script names {}, {are} here. It runs without {them} unless you choose Revise \
             and add {them}.",
            crate::core::name_list(&names)
        ),
    );
}

/// The group a new command goes in: one that is here, none, or the
/// proposed one, which accepting makes where it isn't there.
pub fn group_choice(ui: &mut Ui, a: &Asked, project: ProjectId, proposed: &str, to: &mut String) {
    let none = CommandOrder::default();
    let order = a.s.me.command_order.get(&project).unwrap_or(&none);
    let mut all = vec![String::new()];
    all.extend((0..order.groups.len()).map(|i| outline::full_name(&order.groups, i)));
    let (here, new) = group_here(&order.groups, proposed);
    if new {
        all.push(here.clone());
    }
    if to == proposed {
        *to = here.clone();
    }
    if all.len() == 1 {
        return;
    }
    let words = |way: &str| match way {
        "" => LOOSE.to_string(),
        way if new && way == here => format!("{way} (new)"),
        way => tidy_label(way),
    };
    let label = format!("Group · {}", words(to));
    let button = widgets::dropdown(ui, RichText::new(&label), true);
    let button = said::named(button, &label);
    let start = all.iter().position(|way| outline::same(way, to));
    let tall = menu::room(ui, &button).y.min(360.0);
    let menu = menu::under(&button, "Group").start(start.unwrap_or_default());
    menu.show(|ui| {
        menu::list(ui, tall, |ui| {
            for (i, way) in all.iter().enumerate() {
                if marks::choice(ui, start == Some(i), words(way)).clicked() {
                    *to = way.clone();
                }
            }
        });
    });
}
