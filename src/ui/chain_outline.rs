//! The steps of a chain in its editor: each a row with its command, or a
//! frame for a group of them, under the line that says when it runs.

use super::chain_choices::{limits, pick, repeat, when};
use super::chain_editor::Path;
use super::chain_moves::{Edit, Way, apply, target};
use super::command_fields::named;
use super::theme::{self, Palette};
use super::tips::Tips as _;
use super::{rows, said, widgets};
use crate::chain::{Before, Chain, Group, Item, MAX_DEPTH, Step, When, member, number};
use crate::model::{Command, Project};
use egui::{Button, Frame, Id, Margin, RichText, TextEdit, Ui, vec2};

/// What the rows go by, and what they were asked for this frame.
struct Rows<'a> {
    p: &'a Project,
    /// The chain as it was before this frame, to see what can move.
    was: &'a Chain,
    /// What to say under a step with this command, if anything.
    about: &'a dyn Fn(&Command) -> Option<String>,
    edit: Option<Edit>,
    /// The button the keyboard goes to: its step moved from under it.
    focus: Option<(Path, Way)>,
}

/// The steps of `chain` to change, with a button to add one at each end.
pub(super) fn outline(
    ui: &mut Ui,
    p: &Project,
    chain: &mut Chain,
    about: &dyn Fn(&Command) -> Option<String>,
) {
    let moved = Id::unique("chain step that moved");
    let was = chain.clone();
    let mut rows = Rows {
        p,
        was: &was,
        about,
        edit: None,
        focus: ui
            .data_mut(|d| d.remove_temp::<Option<(Path, Way)>>(moved))
            .flatten(),
    };
    steps(ui, &mut rows, &mut chain.steps, &mut Vec::new());
    if let Some(edit) = rows.edit {
        let to = apply(chain, &edit);
        if let (Some(to), Edit::Move(_, way)) = (to, edit) {
            ui.data_mut(|d| d.insert_temp(moved, Some((to, way))));
        }
    }
}

/// How a group's frame looks, here and where a chain is only read.
pub(super) fn frame(ui: &Ui) -> Frame {
    let pal = Palette::of(ui.ctx());
    Frame::new()
        .fill(pal.ground)
        .inner_margin(Margin::symmetric(12, 10))
        .corner_radius(theme::form(ui.ctx()).radius)
        .stroke((1.0, pal.border()))
}

fn steps(ui: &mut Ui, rows: &mut Rows, items: &mut Vec<Item>, at: &mut Path) {
    let within = numbered(at);
    for n in 0..items.len() {
        let number = number(&within, n);
        let tag = match items[n].is_group() {
            true => format!("group {number}"),
            false => format!("step {number}"),
        };
        let before = Before::of(&items[..n]);
        at.push(n);
        ui.push_id(n, |ui| {
            if n > 0 {
                // Nearer its own step than the one before.
                let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 1.0);
                let condition = items[n].when_mut();
                when(ui, condition, before, !within.is_empty(), &tag);
                ui.spacing_mut().item_spacing.y = gap;
            }
            match &mut items[n] {
                Item::Step(s) => step(ui, rows, s, at, (&number, &tag)),
                Item::Group(g) => group(ui, rows, g, at, (&number, &tag)),
            }
        });
        at.pop();
        ui.add_space(2.0);
    }
    add(ui, rows, items, at);
}

/// "2.1" for the second step's first one.
fn numbered(at: &[usize]) -> String {
    at.iter()
        .fold(String::new(), |within, n| number(&within, *n))
}

fn step(ui: &mut Ui, rows: &mut Rows, s: &mut Step, at: &Path, (number, tag): (&str, &str)) {
    let c = member(rows.p, s.command);
    let muted = Palette::of(ui.ctx()).muted();
    let (picked, ()) = rows::Ends::new(ui, ("chain step", at)).truncate().show(
        ui,
        |ui| {
            widgets::muted(ui, number);
            let label = c.map_or("Missing command", |c| c.label.as_str());
            // Room for some of what it runs beside its name.
            let picked = ui
                .scope(|ui| {
                    ui.set_max_width(ui.available_width() * 0.65);
                    pick(ui, rows.p, Some(s.command), label, tag)
                })
                .inner;
            if let Some(c) = c {
                let line = c.line.lines().next().unwrap_or_default();
                ui.label(widgets::mono(line).small().color(muted))
                    .tip(widgets::mono(&c.line));
            }
            picked
        },
        |ui| {
            repeat(ui, &mut s.repeat, tag);
            controls(ui, rows, at, tag);
        },
    );
    if let Some(r) = &mut s.repeat {
        limits(ui, r, tag);
    }
    if let Some(about) = c.and_then(|c| (rows.about)(c)) {
        widgets::caution(ui, &about);
    }
    if let Some(command) = picked {
        s.command = command;
    }
}

fn group(ui: &mut Ui, rows: &mut Rows, g: &mut Group, at: &mut Path, (number, tag): (&str, &str)) {
    frame(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        rows::Ends::new(ui, ("chain group", &*at)).show(
            ui,
            |ui| {
                widgets::badge(ui, &format!("Group {number}"));
                let edit = TextEdit::singleline(&mut g.name)
                    .id_salt("name")
                    .hint_text("Name (optional)")
                    .char_limit(crate::chain::MAX_NAME_CHARS)
                    .desired_width(ui.available_width());
                let r = widgets::field(ui, edit);
                named(&r, &format!("Name of {tag}"), &g.name);
            },
            |ui| {
                repeat(ui, &mut g.repeat, tag);
                controls(ui, rows, at, tag);
            },
        );
        if let Some(r) = &mut g.repeat {
            limits(ui, r, tag);
        }
        ui.add_space(4.0);
        steps(ui, rows, &mut g.steps, at);
    });
}

/// The buttons that add to the end of the group at `at`.
fn add(ui: &mut Ui, rows: &Rows, items: &mut Vec<Item>, at: &[usize]) {
    let tag = match at {
        [] => "the chain".to_string(),
        _ => format!("group {}", numbered(at)),
    };
    let when = match items.is_empty() {
        true => When::Always,
        false => When::AllPassed,
    };
    ui.horizontal_wrapped(|ui| {
        if let Some(command) = pick(ui, rows.p, None, "+ Add step", &tag) {
            items.push(Item::Step(Step {
                command,
                when,
                repeat: None,
            }));
        }
        if at.len() < MAX_DEPTH {
            let r = ui.button("+ Add group");
            if said::named(r, &format!("+ Add group for {tag}")).clicked() {
                items.push(Item::Group(Group {
                    when,
                    ..Default::default()
                }));
            }
        }
    });
}

fn controls(ui: &mut Ui, rows: &mut Rows, at: &Path, tag: &str) {
    let pal = Palette::of(ui.ctx());
    let button = |ui: &mut Ui, symbol: &str, verb: &str, on: bool, color| {
        let label = format!("{verb} {tag}");
        let b = Button::new(RichText::new(symbol).color(color)).min_size(vec2(26.0, 26.0));
        said::named(ui.add_enabled(on, b), &label).tip(&label)
    };
    let can = |way| target(rows.was, at, way).is_some();
    let focus = rows.focus.as_ref().filter(|(to, _)| to == at);
    // The way it went, unless it can't go further that way.
    let focus = focus.map(|(_, way)| if can(*way) { *way } else { way.other() });
    let mut edit = None;
    for (way, symbol, verb) in [(Way::Up, "↑", "Move up"), (Way::Down, "↓", "Move down")] {
        let r = button(ui, symbol, verb, can(way), pal.ink);
        if focus == Some(way) {
            r.request_focus();
        }
        if r.clicked() {
            edit = Some(Edit::Move(at.clone(), way));
        }
    }
    if button(ui, "×", "Remove", true, pal.removed).clicked() {
        edit = Some(Edit::Remove(at.clone()));
    }
    if edit.is_some() {
        rows.edit = edit;
    }
}
