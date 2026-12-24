//! The steps of a chain in its editor: each a row with its command, or a
//! frame for a group of them, under the line that says when it runs.

use super::chain_choices::{limits, pick, repeat, when};
use super::chain_editor::{Limits, Path};
use super::chain_moves::{Edit, Way, apply, target};
use super::command_fields::named;
use super::theme::{self, Palette};
use super::tips::Tips as _;
use super::{rows, said, widgets};
use crate::chain::{Before, Chain, Group, Item, MAX_DEPTH, Step, When, member, number};
use crate::model::{Command, Project};
use egui::{Button, Frame, Id, Margin, RichText, TextEdit, Ui, UiBuilder, vec2};

/// What the rows go by, and what they were asked for this frame.
struct Rows<'a> {
    p: &'a Project,
    /// The chain as it was before this frame, to see what can move.
    was: &'a Chain,
    limits: &'a mut Limits,
    /// What to say under a step with this command, if anything.
    about: &'a dyn Fn(&Command) -> Option<String>,
    edit: Option<Edit>,
    /// Where a group was added.
    added: Option<Path>,
    focus: Option<Focus>,
}

/// Where the keyboard goes after a change, when the control it was on went
/// elsewhere or away.
#[derive(Clone)]
enum Focus {
    /// The button that moves the step there on, the same way.
    Move(Path, Way),
    /// The button that removes the step there.
    Remove(Path),
    /// The name of the group there.
    Name(Path),
    /// The button that adds a step to the group there.
    Add(Path),
}

impl Focus {
    /// Once `edit` was done, which says what is `now` at hand.
    fn after(edit: Edit, now: Option<Path>) -> Option<Focus> {
        match (edit, now) {
            (Edit::Move(_, way), now) => Some(Focus::Move(now?, way)),
            (Edit::Remove(_), Some(beside)) => Some(Focus::Remove(beside)),
            (Edit::Remove(mut path), None) => {
                path.pop();
                Some(Focus::Add(path))
            }
        }
    }
}

/// The steps of `chain` to change, with a button to add one at each end.
pub(super) fn outline(
    ui: &mut Ui,
    p: &Project,
    chain: &mut Chain,
    limits: &mut Limits,
    about: &dyn Fn(&Command) -> Option<String>,
) {
    let next = Id::unique("where the keyboard goes next in the chain");
    let was = chain.clone();
    let mut rows = Rows {
        p,
        was: &was,
        limits,
        about,
        edit: None,
        added: None,
        focus: ui
            .data_mut(|d| d.remove_temp::<Option<Focus>>(next))
            .flatten(),
    };
    steps(ui, &mut rows, &mut chain.steps, &mut Vec::new());
    let mut focus = rows.added.map(Focus::Name);
    if let Some(edit) = rows.edit {
        // A pointer that removes a step leaves the keyboard where it is.
        let follows = matches!(edit, Edit::Move(..)) || !ui.input(|i| i.pointer.any_click());
        let now = apply(chain, &edit);
        *rows.limits = rows
            .limits
            .drain()
            .filter_map(|(path, fields)| Some((edit.relocate(path, now.as_ref())?, fields)))
            .collect();
        focus = Focus::after(edit, now).filter(|_| follows);
    }
    if focus.is_some() {
        ui.data_mut(|d| d.insert_temp(next, focus));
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
    let row = rows::Ends::new(ui, ("chain step", at)).least(205.0);
    let (picked, ()) = row.truncate().show(
        ui,
        |ui| {
            widgets::badge(ui, number);
            let label = c.map_or("Missing command", |c| c.label.as_str());
            // Room for some of what it runs beside its name.
            let (_, picked) = ui
                .scope(|ui| {
                    ui.set_max_width(ui.available_width() * 0.65);
                    pick(ui, rows.p, Some(s.command), label, tag)
                })
                .inner;
            if let Some(c) = c {
                let line = c.line.lines().next().unwrap_or_default();
                ui.label(widgets::small_mono(line).color(muted))
                    .tip(widgets::mono(&c.line));
            }
            picked
        },
        |ui| {
            repeat(ui, &mut s.repeat, tag);
            controls(ui, rows, at, tag);
        },
    );
    limits(ui, &mut s.repeat, tag, at, rows.limits);
    if let Some(n) = c.and_then(|c| c.minimum_s) {
        widgets::small_muted(ui, super::command_fields::step_rate(n));
    }
    if let Some(about) = c.and_then(|c| (rows.about)(c)) {
        widgets::caution(ui, &about);
    }
    if let Some(command) = picked {
        s.command = command;
    }
}

fn group(ui: &mut Ui, rows: &mut Rows, g: &mut Group, at: &mut Path, (number, tag): (&str, &str)) {
    let name_it = matches!(&rows.focus, Some(Focus::Name(new)) if new == at);
    frame(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let row = rows::Ends::new(ui, ("chain group", &*at)).least(215.0);
        row.show(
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
                if name_it {
                    r.request_focus();
                }
            },
            |ui| {
                repeat(ui, &mut g.repeat, tag);
                controls(ui, rows, at, tag);
            },
        );
        limits(ui, &mut g.repeat, tag, at, rows.limits);
        ui.add_space(4.0);
        steps(ui, rows, &mut g.steps, at);
    });
}

/// The buttons that add to the end of the group at `at`.
fn add(ui: &mut Ui, rows: &mut Rows, items: &mut Vec<Item>, at: &Path) {
    let tag = match &at[..] {
        [] => "the chain".to_string(),
        _ => format!("group {}", numbered(at)),
    };
    let when = match items.is_empty() {
        true => When::Always,
        false => When::AllPassed,
    };
    let mut buttons = |ui: &mut Ui| {
        let (r, picked) = pick(ui, rows.p, None, "+ Add step", &tag);
        if matches!(&rows.focus, Some(Focus::Add(to)) if to == at) {
            r.request_focus();
        }
        if let Some(command) = picked {
            items.push(Item::Step(Step {
                command,
                when,
                repeat: None,
            }));
        }
        if at.len() < MAX_DEPTH {
            let r = ui.button("+ Add group");
            if said::named(r, &format!("+ Add group for {tag}")).clicked() {
                rows.added = Some([&at[..], &[items.len()]].concat());
                items.push(Item::Group(Group {
                    when,
                    ..Default::default()
                }));
            }
        }
        // Several groups can end together, with one row of Add buttons
        // following another. Say where the next step will land.
        if !at.is_empty() {
            widgets::small_muted(ui, format!("In {tag}"));
        }
    };
    // Known by its group, not its place, so the keyboard holds on to the
    // button that adds steps while those move it down.
    let known = UiBuilder::new().scope_id(Id::unique(("add to chain", at)));
    ui.scope_builder(known, |ui| ui.horizontal_wrapped(&mut buttons));
}

fn controls(ui: &mut Ui, rows: &mut Rows, at: &Path, tag: &str) {
    let pal = Palette::of(ui.ctx());
    let button = |ui: &mut Ui, symbol: &str, verb: &str, on: bool, color| {
        let label = format!("{verb} {tag}");
        let b = Button::new(RichText::new(symbol).color(color)).min_size(vec2(26.0, 26.0));
        said::named(ui.add_enabled(on, b), &label).tip(&label)
    };
    let can = |way| target(rows.was, at, way).is_some();
    let on = match &rows.focus {
        // The way it went, unless it can't go further that way.
        Some(Focus::Move(to, way)) if to == at => Some(if can(*way) { *way } else { way.other() }),
        _ => None,
    };
    let mut edit = None;
    for (way, symbol, verb) in [(Way::Up, "↑", "Move up"), (Way::Down, "↓", "Move down")] {
        let r = button(ui, symbol, verb, can(way), pal.ink);
        if on == Some(way) {
            r.request_focus();
        }
        if r.clicked() {
            edit = Some(Edit::Move(at.clone(), way));
        }
    }
    let r = button(ui, "×", "Remove", true, pal.removed);
    if matches!(&rows.focus, Some(Focus::Remove(to)) if to == at) {
        r.request_focus();
    }
    if r.clicked() {
        edit = Some(Edit::Remove(at.clone()));
    }
    if edit.is_some() {
        rows.edit = edit;
    }
}
