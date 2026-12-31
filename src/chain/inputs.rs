//! What a chain asks for before it runs, for whoever asks from another
//! computer. One command can stand in a chain twice, and two can each ask
//! for a tag, so an input goes by its step's number and its variable:
//! "2.1.INPUT_TAG". Here they all are in one list, as a command's are.

use super::{Args, Chain, Shown};
use crate::command_inputs::{self, Input};
use crate::input_types::{self, InputType};
use crate::run_files::{FileInput, RunFolder};
use std::path::PathBuf;

/// An input of one step of a chain.
#[derive(Clone, Debug, PartialEq)]
pub struct StepInput<'a> {
    /// The number of the step that asks for it.
    pub step: String,
    pub command: &'a Shown,
    pub input: Input,
    pub kind: InputType,
}

impl StepInput<'_> {
    pub fn key(&self) -> String {
        key(&self.step, &self.input.var)
    }

    /// What this computer's user reads it as.
    pub fn name(&self) -> String {
        name(&self.input.label, &self.step)
    }
}

/// The input `label` of the step numbered `step`, in words: two steps can
/// ask for the same.
pub fn name(label: &str, step: &str) -> String {
    format!("{label} of step {step}")
}

/// How the input `var` of the step numbered `step` is called.
pub fn key(step: &str, var: &str) -> String {
    format!("{step}.{var}")
}

impl Shown {
    /// What its script asks for. A built-in step has none: its `line` is in
    /// words, which can hold a computer's name.
    pub fn inputs(&self) -> Vec<Input> {
        match self.built_in {
            Some(_) => Vec::new(),
            None => command_inputs::inputs(&self.line),
        }
    }
}

impl Chain<Shown> {
    /// Every input of every step, in the order they stand.
    pub fn inputs(&self) -> Vec<StepInput<'_>> {
        let mut all = Vec::new();
        for (step, s) in self.numbered() {
            for input in s.command.inputs() {
                all.push(StepInput {
                    step: step.clone(),
                    command: &s.command,
                    kind: input_types::type_of(&s.command.input_types, &input.var),
                    input,
                });
            }
        }
        all
    }

    /// Those that take files, each with a place of its own in the folder
    /// that keeps the files of a run.
    pub fn file_inputs(&self) -> Vec<FileInput> {
        let inputs = self.inputs().into_iter().enumerate();
        inputs
            .filter_map(|(n, i)| {
                Some(FileInput {
                    takes: i.kind.files()?,
                    var: i.key(),
                    label: i.input.label,
                    place: n + 1,
                })
            })
            .collect()
    }
}

/// The values and the files for a run on another computer, each by the key
/// of its input.
pub type Sent = (Vec<(String, String)>, Vec<(String, Vec<PathBuf>)>);

impl<C> Chain<C> {
    /// What to send for a run with `args`, one for each step.
    pub fn sent(&self, args: Vec<Args>) -> Sent {
        let (mut values, mut files) = Sent::default();
        for ((step, _), args) in self.numbered().into_iter().zip(args) {
            let given = args.values.into_iter();
            values.extend(given.map(|(var, value)| (key(&step, &var), value)));
            let chosen = args.files.into_iter();
            files.extend(chosen.map(|(var, paths)| (key(&step, &var), paths)));
        }
        (values, files)
    }

    /// What a paired computer sent for a run, step by step: the values by
    /// the keys above, and the files as they were kept in `files`.
    pub fn args(&self, values: &[(String, String)], files: Option<&RunFolder>) -> Vec<Args> {
        let steps = self.numbered().into_iter().map(|(step, _)| {
            let mine = |sent: &str| {
                let (of, var) = sent.rsplit_once('.')?;
                (of == step).then(|| var.to_string())
            };
            Args {
                values: values
                    .iter()
                    .filter_map(|(sent, value)| Some((mine(sent)?, value.clone())))
                    .collect(),
                files: files
                    .into_iter()
                    .flat_map(RunFolder::kept)
                    .filter_map(|(sent, paths)| Some((mine(&sent)?, paths)))
                    .collect(),
            }
        });
        steps.collect()
    }
}

#[cfg(test)]
#[path = "inputs_tests.rs"]
mod tests;
