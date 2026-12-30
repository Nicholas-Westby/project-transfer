//! The boxes a run sheet asks a command's input values in, one for each
//! input, each held to its input's type. What doesn't fit is said under
//! its box once the box is left, and under every box once Run was clicked;
//! the sheet then stays open instead of running.

use super::file_preview::Opened;
use super::input_files::{self, Chooser, files_box};
use super::theme::Palette;
use super::value_box::{Shown, small, value_box};
use super::widgets;
use crate::command_inputs;
use crate::input_types::{self, InputType, TypedInput};
use crate::model::Os;
use crate::run_files::{self, FileInput, Origin, Problem};
use egui::{Align, Ui};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The files chosen for each input that takes them, by variable.
pub type Chosen = Vec<(String, Vec<PathBuf>)>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values {
    /// What has been typed, by variable.
    pub typed: BTreeMap<String, String>,
    /// The files chosen for each input that takes files, by variable.
    pub files: BTreeMap<String, Vec<PathBuf>>,
    /// Which of them show in place.
    opened: BTreeMap<String, Opened>,
    /// What looking at them found, kept until they change: not looked at
    /// again for each frame.
    looked: Option<Looked>,
    /// The first box has had the keyboard once, so typing can start at once.
    pub focused: bool,
    /// Run was clicked while a value didn't fit, so every such box says so.
    pub tried: bool,
    /// Bring the first box that doesn't fit into view, once: Run was just
    /// clicked, and a long sheet may have it out of sight.
    pub jump: bool,
    /// The step of a chain it is for. Its boxes are named after it, as two
    /// steps can ask for the same input.
    step: Option<String>,
    /// The input whose box has the keyboard, by variable.
    at: Option<String>,
    /// An explicit choice stays independent even when two values match again.
    own: BTreeSet<String>,
}

/// Whose word a sheet's check is.
#[derive(Clone, Copy, Debug)]
pub enum Judge<'a> {
    /// This computer runs the command, in this folder once the project
    /// has one: what doesn't fit here does not run.
    Here(Option<&'a Path>),
    /// Another computer runs it, on this system, and has the last word, so
    /// what this one can't judge is left to it.
    There(Os),
}

impl Judge<'_> {
    pub(super) fn check(self, kind: &InputType, value: &str) -> Result<(), String> {
        match self {
            Judge::Here(folder) => kind.check(value, folder),
            Judge::There(os) => input_types::check_sent(kind, value, os),
        }
    }

    /// The system whose rules for names the files' copies keep, and where
    /// the files come from as the computer with it sees them.
    fn rules(self) -> (Os, Origin) {
        match self {
            Judge::Here(_) => (Os::current(), Origin::Here),
            Judge::There(os) => (os, Origin::Afar),
        }
    }
}

/// The files chosen as they were looked at.
#[derive(Clone, Debug, PartialEq)]
struct Looked {
    files: BTreeMap<String, Vec<PathBuf>>,
    rules: (Os, Origin),
    problems: Vec<Problem>,
    sizes: BTreeMap<PathBuf, u64>,
}

impl Values {
    /// For the step `number` of a chain. The keyboard starts at the top of
    /// the sheet, so a box at the end never scrolls a step off it before
    /// anyone has read it.
    pub fn of_step(number: &str) -> Values {
        Values {
            focused: true,
            step: Some(number.into()),
            ..Default::default()
        }
    }

    /// Whether nothing is typed or chosen, so a stray click may close the
    /// sheet.
    pub fn blank(&self) -> bool {
        self.typed.values().all(|v| v.trim().is_empty()) && self.files.values().all(Vec::is_empty)
    }

    /// Cached while the sheet is open and refreshed on Run. Missing
    /// files get their own errors and still count towards the limit.
    pub(super) fn file_sizes(&self) -> impl Iterator<Item = u64> {
        self.files.values().flatten().map(|path| {
            self.looked
                .as_ref()
                .and_then(|l| l.sizes.get(path))
                .copied()
                .unwrap_or(0)
        })
    }

    /// Looks at the files chosen, once for each choice.
    fn look(&mut self, inputs: &[FileInput], rules: (Os, Origin)) {
        // Files for an input that no longer takes them, which no box would
        // show, and none of which would go.
        self.files
            .retain(|var, _| inputs.iter().any(|i| i.var == *var));
        let same = self.looked.as_ref();
        if same.is_some_and(|l| l.files == self.files && l.rules == rules) {
            return;
        }
        let chosen: Chosen = self.files.clone().into_iter().collect();
        let (os, origin) = rules;
        let problems = run_files::gather(inputs, &chosen, os, origin)
            .err()
            .unwrap_or_default();
        let all = self.files.values().flatten();
        let sizes = all
            .filter_map(|p| Some((p.clone(), std::fs::metadata(p).ok()?.len())))
            .collect();
        self.looked = Some(Looked {
            files: self.files.clone(),
            rules,
            problems,
            sizes,
        });
    }

    /// A box for each input of `line`; one that takes files has a button
    /// that opens the picker of `chooser`.
    pub(super) fn boxes(
        &mut self,
        ui: &mut Ui,
        line: &str,
        types: &[TypedInput],
        judge: Judge,
        chooser: Chooser,
        earlier: &[Values],
    ) {
        // What no value gets past, said once above them all. Another
        // computer says so itself when it is the one that runs this.
        if let (Judge::Here(_), Some(why)) = (judge, input_types::unfit(types, line)) {
            ui.add_space(8.0);
            let said = small(ui, &why, Palette::of(ui.ctx()).removed);
            if std::mem::take(&mut self.jump) {
                said.scroll_to_me(Some(Align::Center));
            }
        }
        let types = read(types);
        let file_inputs = run_files::file_inputs(line, types);
        // Inherited files must be in place before checking their sizes.
        for input in &file_inputs {
            if !self.own.contains(&input.var)
                && let Some(files) = earlier.iter().find_map(|v| v.files.get(&input.var))
            {
                let chosen = self.files.entry(input.var.clone()).or_default();
                if chosen != files {
                    chosen.clone_from(files);
                    self.opened.remove(&input.var);
                }
            }
        }
        self.look(&file_inputs, judge.rules());
        let looked = self.looked.as_ref().expect("just looked");
        let sizes = |p: &Path| looked.sizes.get(p).copied();
        self.at = None;
        for (n, input) in command_inputs::inputs(line).iter().enumerate() {
            let kind = input_types::type_of(types, &input.var);
            let name = match &self.step {
                Some(step) => crate::chain::name(&input.label, step),
                None => input.label.clone(),
            };
            let first = earlier.iter().find(|v| {
                !self.own.contains(&input.var)
                    && match kind.files() {
                        Some(_) => v.files.contains_key(&input.var),
                        None => v.typed.contains_key(&input.var),
                    }
            });
            let changed = if let Some(takes) = kind.files() {
                let problems = looked.problems.iter();
                let shown = input_files::Shown {
                    name: &name,
                    focus: n == 0 && !self.focused,
                    tried: self.tried,
                    jump: &mut self.jump,
                    problems: problems
                        .filter(|p| p.var.as_ref() == Some(&input.var))
                        .collect(),
                    sizes: &sizes,
                };
                let chosen = input_files::Chosen {
                    files: self.files.entry(input.var.clone()).or_default(),
                    opened: self.opened.entry(input.var.clone()).or_default(),
                };
                files_box(ui, input, takes, chosen, chooser, shown)
            } else {
                let value = self.typed.entry(input.var.clone()).or_default();
                if let Some(first) = first
                    && *value != first.typed[&input.var]
                {
                    value.clone_from(&first.typed[&input.var]);
                }
                let state = Shown {
                    name: &name,
                    focus: n == 0 && !self.focused,
                    tried: self.tried,
                    typing: first.is_some_and(|v| v.at.as_ref() == Some(&input.var)),
                    jump: &mut self.jump,
                };
                let response = value_box(ui, input, &kind, value, judge, state);
                if response.has_focus() {
                    self.at = Some(input.var.clone());
                }
                response.changed()
            };
            if changed && first.is_some() {
                self.own.insert(input.var.clone());
            } else if let Some(step) = first.and_then(|v| v.step.as_deref()) {
                widgets::small_muted(
                    ui,
                    format!(
                        "{} follows step {step} until you change it here.",
                        input.label
                    ),
                );
            }
        }
        let whole: Vec<&Problem> = looked.problems.iter().filter(|p| p.var.is_none()).collect();
        if let Some(said) = input_files::whole(ui, &whole)
            && std::mem::take(&mut self.jump)
        {
            said.scroll_to_me(Some(Align::Center));
        }
        self.focused = true;
        self.jump = false;
    }

    /// The values to run with, and the files chosen for the inputs that
    /// take them; nothing while one doesn't fit.
    pub fn to_run(
        &mut self,
        line: &str,
        types: &[TypedInput],
        judge: Judge,
    ) -> Option<(Vec<(String, String)>, Chosen)> {
        let values: Vec<(String, String)> = command_inputs::inputs(line)
            .into_iter()
            .map(|i| {
                let kind = input_types::type_of(read(types), &i.var);
                let typed = self.typed.get(&i.var).map_or("", |v| v.as_str());
                (i.var, as_sent(&kind, typed).to_string())
            })
            .collect();
        let stopped = match judge {
            Judge::Here(folder) => input_types::refusal(types, line, &values, folder).is_some(),
            Judge::There(os) => input_types::asking_problem(types, line, &values, os).is_some(),
        };
        // Looked at again: a file may have gone while the sheet was open.
        let file_inputs = run_files::file_inputs(line, read(types));
        self.looked = None;
        self.look(&file_inputs, judge.rules());
        let unfit = self.looked.as_ref().is_some_and(|l| !l.problems.is_empty());
        if stopped || unfit {
            (self.tried, self.jump) = (true, true);
            return None;
        }
        let files = file_inputs.into_iter().map(|i| {
            let chosen = self.files.get(&i.var).cloned().unwrap_or_default();
            (i.var, chosen)
        });
        Some((values, files.collect()))
    }
}

/// The types a sheet holds its boxes to: none of them once they are more
/// than a computer reads, when every box takes what is typed as it is.
fn read(types: &[TypedInput]) -> &[TypedInput] {
    match input_types::too_many(types) {
        true => &[],
        false => types,
    }
}

/// What is typed as the command gets it.
pub(super) fn as_sent<'a>(kind: &InputType, typed: &'a str) -> &'a str {
    trimmed(typed, kind.several_lines())
}

/// A line break after a value comes with pasting; in a value of one
/// line, so do spaces around it.
pub(super) fn trimmed(typed: &str, several_lines: bool) -> &str {
    match several_lines {
        true => typed.trim_end(),
        false => typed.trim(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_for_an_input_that_no_longer_takes_them_neither_block_nor_go() {
        let mut values = Values::default();
        let notes = PathBuf::from("/nowhere/notes.md");
        values.files.insert("INPUT_NOTES".into(), vec![notes]);
        values.typed.insert("INPUT_NOTES".into(), "ready".into());
        // It takes text now: its command changed while the sheet was open.
        let got = values.to_run("echo \"$INPUT_NOTES\"", &[], Judge::There(Os::Linux));
        let (typed, files) = got.expect("nothing stands in its way");
        assert_eq!(typed, [("INPUT_NOTES".to_string(), "ready".to_string())]);
        assert!(files.is_empty());
        assert!(values.files.is_empty());
    }
}
