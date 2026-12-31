//! A chain to read: each step with what it runs, when and how often, and
//! groups in frames. The sheet that runs a chain shows it like this, here
//! and on a paired computer that may run it.

use super::chain_outline::frame;
use super::input_files::Chooser;
use super::input_values::{Judge, Values};
use super::theme::Palette;
use super::widgets;
use crate::chain::{Args, Before, Chain, Item, Repeat, Shown, number};
use crate::model::Os;
use egui::text::LayoutJob;
use egui::{Align, Color32, FontSelection, Label, RichText, Ui};
use std::path::Path;

/// What is typed for the inputs of each step, in the order they stand. Two
/// steps that ask for the same input have a box each, and what is typed in
/// the first goes into the second until that gets a value of its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepValues(Vec<Values>);

impl StepValues {
    pub fn of<C>(chain: &Chain<C>) -> StepValues {
        let steps = chain.numbered().into_iter();
        StepValues(steps.map(|(n, _)| Values::of_step(&n)).collect())
    }

    /// Whether nothing is typed or chosen, so a stray click may close the
    /// sheet.
    pub fn blank(&self) -> bool {
        self.0.iter().all(Values::blank)
    }

    pub fn any_files(&self) -> bool {
        self.0
            .iter()
            .flat_map(|v| v.files.values())
            .any(|f| !f.is_empty())
    }

    /// Local steps copy their files separately. A remote chain sends
    /// them all together, even for steps that may end up skipped.
    pub(super) fn combined_problem(&self) -> Option<String> {
        use crate::run_files::{MAX_BYTES, MAX_FILES};
        let steps = self.0.iter().filter(|v| v.file_sizes().next().is_some());
        if steps.clone().take(2).count() < 2 {
            return None;
        }
        let sizes = steps.flat_map(Values::file_sizes);
        let (count, bytes) = sizes.fold((0usize, 0u64), |(n, sum), size| {
            (n + 1, sum.saturating_add(size))
        });
        if count > MAX_FILES {
            return Some(format!(
                "This chain would send {count} files. Remove files to stay within {MAX_FILES} across all steps."
            ));
        }
        (bytes > MAX_BYTES).then(|| format!(
            "This chain would send {}. Choose smaller files to stay within {} across all steps.",
            crate::units::size(bytes), crate::units::size(MAX_BYTES)
        ))
    }

    /// What each step runs with, or nothing while a value doesn't fit:
    /// every box with such a value then says so.
    pub fn args(&mut self, chain: &Chain<Shown>, judge: Judge) -> Option<Vec<Args>> {
        let steps = chain.numbered().into_iter().zip(&mut self.0);
        let all: Vec<Option<Args>> = steps
            .map(|((_, s), typed)| {
                let c = &s.command;
                let judge = judge_of(c, judge);
                let (values, files) = typed.to_run(&c.line, &c.input_types, judge)?;
                Some(Args { values, files })
            })
            .collect();
        // Only the first of them is brought into view.
        let mut jumps = self.0.iter_mut().filter(|v| v.jump);
        jumps.next();
        jumps.for_each(|v| v.jump = false);
        all.into_iter().collect()
    }

    /// The boxes of the step at `n` among all of them.
    fn boxes(&mut self, ui: &mut Ui, n: usize, c: &Shown, judge: Judge, chooser: Chooser) {
        let Some((values, earlier)) = self.0.get_mut(..=n).and_then(|v| v.split_last_mut()) else {
            return;
        };
        let judge = judge_of(c, judge);
        values.boxes(ui, &c.line, &c.input_types, judge, chooser, earlier);
    }
}

/// A value that names a file is looked for in the folder that the step
/// runs in, which isn't the chain's own for every one.
fn judge_of<'a>(c: &'a Shown, chain: Judge<'a>) -> Judge<'a> {
    match (chain, &c.project) {
        (Judge::Here(_), Some(_)) => Judge::Here(c.folder.as_deref()),
        _ => chain,
    }
}

/// Where a chain runs: on which system, and the name of the computer if it
/// is another one.
#[derive(Clone, Copy)]
pub(super) struct On<'a> {
    pub os: Os,
    pub other: Option<&'a str>,
}

impl On<'_> {
    pub fn here() -> On<'static> {
        On {
            os: Os::current(),
            other: None,
        }
    }
}

/// `chain`, which runs `on` a computer, with a box for each value its steps
/// ask for.
pub(super) fn steps_with_boxes(
    ui: &mut Ui,
    chain: &Chain<Shown>,
    values: &mut StepValues,
    (judge, on): (Judge, On),
    chooser: Chooser,
) {
    let mut at = 0;
    let mut each = |ui: &mut Ui, number: &str, repeat: Option<Repeat>, c: &Shown| {
        step(ui, number, repeat, c, on);
        values.boxes(ui, at, c, judge, chooser);
        at += 1;
    };
    list(ui, &chain.steps, "", &mut each, &|ui, name| {
        ui.label(RichText::new(name).strong());
    });
}

/// Draws one command of a chain, given its number and how it repeats.
type Each<'a, C> = &'a mut dyn FnMut(&mut Ui, &str, Option<Repeat>, &C);

/// The steps of a group, or of the chain, each under the line that says
/// when it runs. `named` draws the name of a group that has one.
pub(super) fn list<C>(
    ui: &mut Ui,
    items: &[Item<C>],
    within: &str,
    each: Each<'_, C>,
    named: &dyn Fn(&mut Ui, &str),
) {
    for (n, item) in items.iter().enumerate() {
        let number = number(within, n);
        if n > 0 {
            ui.add_space(8.0);
            let before = Before::of(&items[..n]);
            widgets::small_muted(ui, item.when().said(before, !within.is_empty()));
        }
        ui.push_id(n, |ui| match item {
            Item::Step(s) => each(ui, &number, s.repeat, &s.command),
            Item::Group(g) => {
                // No fill: the texts in it have that one in some sheets.
                let frame = frame(ui).fill(Color32::TRANSPARENT);
                frame.show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        widgets::badge(ui, &format!("Group {number}"));
                        if !g.name.is_empty() {
                            named(ui, &g.name);
                        }
                        repeats(ui, g.repeat);
                    });
                    ui.add_space(4.0);
                    list(ui, &g.steps, &number, each, named);
                });
            }
        });
    }
}

/// "Until it passes, up to 5 times", when there is more than once to it.
pub(super) fn repeats(ui: &mut Ui, repeat: Option<Repeat>) {
    if let Some(r) = repeat {
        widgets::badge(ui, &r.said());
    }
}

pub(super) fn step(ui: &mut Ui, number: &str, repeat: Option<Repeat>, c: &Shown, on: On) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("{number}   {}", c.title())).strong());
        repeats(ui, repeat);
        if c.created_on != on.os && c.built_in.is_none() {
            widgets::small_muted(ui, format!("Made on {}", c.created_on.name()));
        }
    });
    if let Some(project) = &c.project {
        runs_in(ui, project, c.folder.as_deref());
    }
    if !c.description.is_empty() {
        widgets::small_muted(ui, &c.description);
    }
    let ink = Palette::of(ui.ctx()).ink;
    // What the app does itself is told in words, and a script as it is.
    let text = match (&c.built_in, on.other) {
        (Some(b), Some(other)) => RichText::new(b.about_on(other)).small(),
        (Some(b), None) => RichText::new(b.about()).small(),
        (None, _) => widgets::mono(&c.line),
    };
    ui.add(Label::new(text.color(ink)).wrap());
}

/// Where a step of another project runs, unlike the rest of its chain.
/// `folder` is unknown for one on another computer, which doesn't tell.
fn runs_in(ui: &mut Ui, project: &str, folder: Option<&Path>) {
    let muted = Palette::of(ui.ctx()).muted();
    let mut job = LayoutJob::default();
    let mut add = |text: RichText| {
        let text = text.color(muted);
        text.append_to(&mut job, ui.style(), FontSelection::Default, Align::Center);
    };
    match folder {
        Some(folder) => {
            add(RichText::new("Runs in ").small());
            add(widgets::small_mono(widgets::display_path(folder)));
        }
        None => add(RichText::new(format!("Runs in the primary folder of {project}")).small()),
    }
    ui.add(Label::new(job).wrap());
}

/// The steps as plain lines, for a tip on a row that has no room for them:
/// the first few, and how many more there are.
pub(super) fn outlined(chain: &Chain<Shown>) -> String {
    const MOST: usize = 20;
    let mut lines = Vec::new();
    said(&mut lines, &chain.steps, "");
    let more = lines.len().saturating_sub(MOST);
    if more > 0 {
        lines.truncate(MOST);
        lines.push(format!("… and {more} more"));
    }
    lines.join("\n")
}

fn said(lines: &mut Vec<String>, items: &[Item<Shown>], within: &str) {
    for (n, item) in items.iter().enumerate() {
        let number = number(within, n);
        let indent = "    ".repeat(number.split('.').count() - 1);
        let name = match item {
            Item::Step(s) => s.command.title(),
            Item::Group(g) if g.name.is_empty() => "Group".into(),
            Item::Group(g) => g.name.clone(),
        };
        let often = item
            .repeat()
            .map_or(String::new(), |r| format!(" ({})", r.said()));
        lines.push(format!("{indent}{number}  {name}{often}"));
        if let Item::Group(g) = item {
            said(lines, &g.steps, &number);
        }
    }
}
