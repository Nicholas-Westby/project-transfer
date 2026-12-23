//! What a command's input may be given. A command's text names its inputs
//! (`command_inputs`); here each can be held to a type, such as a whole
//! number or a date, and a value that doesn't fit stops the run before
//! anything starts. An input without a type takes any text, as every
//! input did before there were types.
//!
//! The types are the app's own (`builtin`) and the ones a person makes in
//! Settings (`custom`). A command carries the whole of a custom type, so
//! the computer that runs it checks values the same way without those
//! settings.

mod builtin;
mod checks;
mod custom;
mod flaws;
mod kind;
mod limits;
mod odd;
mod path;
mod pattern;
mod reading;
mod required;
mod stored;
mod words;

pub use builtin::{BUILTINS, Builtin, Kind, TEXT, find};
pub use custom::{
    CustomType, InputTypeId, MAX_CUSTOM_TYPES, MAX_EXAMPLE_CHARS, MAX_EXAMPLES, MAX_NAME_CHARS,
};
pub use flaws::{Flaw, Part};
pub use kind::{Files, InputType};
pub use limits::{BATCH, MAX_TYPED_INPUTS, check_sent, from_afar, refusal, too_many, unfit};
pub use pattern::MAX_PATTERN_CHARS;

use crate::command_inputs::{self, Input};
use crate::model::Os;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::Path;

/// The type one input of a command was given, by the variable it fills.
/// Whatever narrows what an input takes goes inside `kind`, never beside
/// it: a version that doesn't know a part of a type refuses to judge it
/// (`InputType::Newer`), while a field it doesn't know here is dropped,
/// and the input read as taking more than it does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypedInput {
    pub var: String,
    #[serde(rename = "type")]
    pub kind: InputType,
}

/// A value that doesn't fit its input's type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub input: Input,
    /// What follows the input's name: "must be a whole number, such as 42."
    pub why: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.input.label, self.why)
    }
}

/// The type `var` was given, if any.
pub fn of<'a>(types: &'a [TypedInput], var: &str) -> Option<&'a InputType> {
    types.iter().find(|t| t.var == var).map(|t| &t.kind)
}

/// The type of `var`: the one it was given, or any text.
pub fn type_of(types: &[TypedInput], var: &str) -> InputType {
    of(types, var)
        .cloned()
        .unwrap_or_else(|| InputType::builtin(TEXT))
}

/// The first of `line`'s inputs whose value in `env` doesn't fit its type,
/// any text where it was given none.
/// A typed input without a value is held to its type as an empty one.
/// A run asks `refusal`, which also knows what stops a command whole. An
/// input that takes files is left out: its value is a path the computer
/// that runs the command makes, for files `run_files` holds to its rules.
fn problem(
    types: &[TypedInput],
    line: &str,
    env: &[(String, String)],
    folder: Option<&Path>,
) -> Option<Problem> {
    first_problem(types, line, env, |kind, value| kind.check(value, folder))
}

fn first_problem(
    types: &[TypedInput],
    line: &str,
    env: &[(String, String)],
    check: impl Fn(&InputType, &str) -> Result<(), String>,
) -> Option<Problem> {
    command_inputs::inputs(line).into_iter().find_map(|input| {
        let kind = type_of(types, &input.var);
        if kind.files().is_some() {
            return None;
        }
        let value = env.iter().find(|(var, _)| *var == input.var);
        let value = value.map_or("", |(_, v)| v.as_str());
        let why = check(&kind, value).err()?;
        Some(Problem { input, why })
    })
}

/// `problem` as a computer sees it that only asks one with the system
/// `there` for the run (`check_sent`).
pub fn asking_problem(
    types: &[TypedInput],
    line: &str,
    env: &[(String, String)],
    there: Os,
) -> Option<Problem> {
    if too_many(types) {
        return None;
    }
    first_problem(types, line, env, |kind, value| {
        check_sent(kind, value, there)
    })
}

/// `types` as a command with this text keeps them: one for each input the
/// text still has, in its order. Any text is what an input is without a
/// type, so it is not kept as one.
/// Nor is it kept that an input is required where its type, one of the
/// app's own, never takes an empty value: it says nothing more there, and
/// a version from before inputs could be required would run nothing with
/// it.
pub fn for_line(types: &[TypedInput], line: &str) -> Vec<TypedInput> {
    command_inputs::inputs(line)
        .into_iter()
        .filter_map(|input| types.iter().find(|t| t.var == input.var))
        .filter(|t| t.kind != InputType::builtin(TEXT))
        .map(|t| {
            let base = t.kind.base();
            let says_it = base.builtin_kind().is_some() && base.needs_answer() == Some(true);
            TypedInput {
                var: t.var.clone(),
                kind: if says_it { base } else { &t.kind }.clone(),
            }
        })
        .collect()
}

#[cfg(test)]
mod carried_tests;
#[cfg(test)]
mod newer_tests;
#[cfg(test)]
mod reference_tests;
#[cfg(test)]
mod tests;
