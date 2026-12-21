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
mod limits;
mod path;
mod pattern;
mod reading;
mod stored;
mod words;

pub use builtin::{BUILTINS, Builtin, Kind, TEXT, find};
pub use custom::{
    CustomType, InputTypeId, MAX_CUSTOM_TYPES, MAX_EXAMPLE_CHARS, MAX_EXAMPLES, MAX_NAME_CHARS,
};
pub use flaws::{Flaw, Part};
pub use limits::{MAX_TYPED_INPUTS, from_afar, refusal, too_many, unfit};
pub use pattern::MAX_PATTERN_CHARS;

use crate::command_inputs::{self, Input};
use serde::{Deserialize, Serialize};
use serde_json::Value;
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputType {
    /// One of the app's own, by its id. Kept as written, so that a type a
    /// newer version added comes through this one whole. This version
    /// won't run a command with a type it doesn't know.
    Builtin(String),
    /// One its user made in Settings, whole.
    Custom(CustomType),
    /// A type as a newer version wrote it, in a shape this one can't
    /// read: a kind of type added later, or a custom type with more to it
    /// than a pattern and the three ticks. Kept as it came, for the
    /// computers that can read it. This version can't tell what it asks
    /// of a value, so it won't run a command with it.
    Newer(Value),
}

/// How many files an input of one of the two types that take files takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Files {
    One,
    Any,
}

/// What a value is told when this version can't judge its type.
const NOT_KNOWN: &str = "has a type this version of Project Transfer does not know. Update \
     Project Transfer on the computer that runs the command.";

impl InputType {
    pub fn builtin(id: &str) -> InputType {
        InputType::Builtin(id.to_string())
    }

    /// The app's own type this is, if this version has it.
    fn known(&self) -> Option<&'static Builtin> {
        match self {
            InputType::Builtin(id) => find(id),
            InputType::Custom(_) | InputType::Newer(_) => None,
        }
    }

    /// Whether this version can tell what fits. It can't for a type a
    /// newer version added, or a pattern it can't read.
    pub fn judged_here(&self) -> bool {
        match self {
            InputType::Builtin(id) => find(id).is_some(),
            InputType::Custom(c) => c.readable(),
            InputType::Newer(_) => false,
        }
    }

    /// Which of the app's own types it is, for a window that asks for
    /// some of them in its own way.
    pub fn builtin_kind(&self) -> Option<Kind> {
        self.known().map(|b| b.kind)
    }

    /// Whether it takes files the asking computer sends, and how many.
    pub fn files(&self) -> Option<Files> {
        match self.builtin_kind()? {
            Kind::File => Some(Files::One),
            Kind::Files => Some(Files::Any),
            _ => None,
        }
    }

    /// What the control API calls it.
    pub fn id(&self) -> &str {
        match self {
            InputType::Builtin(id) => id,
            InputType::Custom(_) => "custom",
            // Never what that version calls it: it may be a custom type
            // with more to it, and `custom` promises the rule in parts.
            InputType::Newer(_) => "unknown",
        }
    }

    pub fn name(&self) -> String {
        match (self, self.known()) {
            (InputType::Custom(c), _) => c.name.clone(),
            (_, Some(b)) => b.name.to_string(),
            (InputType::Newer(v), _) => match v["custom"]["name"].as_str() {
                Some(name) => format!("{name}, from a newer version"),
                None => "A type from a newer version".to_string(),
            },
            (_, None) => "A type from a newer version".to_string(),
        }
    }

    /// The rule in full.
    pub fn accepts(&self) -> String {
        match (self, self.known()) {
            (InputType::Custom(c), _) => c.accepts(),
            (_, Some(b)) => b.accepts.to_string(),
            (_, None) => {
                "Only a newer version of Project Transfer knows what fits this.".to_string()
            }
        }
    }

    /// Values that fit.
    pub fn valid(&self) -> Vec<String> {
        match (self, self.known()) {
            (InputType::Custom(c), _) => c.valid.clone(),
            (_, Some(b)) => b.valid.iter().map(|v| v.to_string()).collect(),
            (_, None) => Vec::new(),
        }
    }

    /// Values that don't.
    pub fn invalid(&self) -> Vec<String> {
        match (self, self.known()) {
            (InputType::Custom(c), _) => c.invalid.clone(),
            (_, Some(b)) => b.invalid.iter().map(|v| v.to_string()).collect(),
            (_, None) => Vec::new(),
        }
    }

    /// Whether a value may have line breaks.
    pub fn several_lines(&self) -> bool {
        match (self, self.known()) {
            (InputType::Custom(c), _) => c.several_lines,
            (_, Some(b)) => b.several_lines(),
            (_, None) => true,
        }
    }

    /// Whether `value` fits; see `Builtin::check` for `folder`. The error
    /// follows the input's name, as in "Count must be a whole number, such
    /// as 42. It is empty.", and never repeats the value, which may be a
    /// secret.
    pub fn check(&self, value: &str, folder: Option<&Path>) -> Result<(), String> {
        let (must, reason) = match (self, self.known()) {
            (InputType::Custom(c), _) => {
                let Err(reason) = c.check(value) else {
                    return Ok(());
                };
                let must = match c.valid.first() {
                    Some(example) => {
                        let example = words::one_line(example);
                        format!("fit the type “{}”, such as {example}", c.name)
                    }
                    None => format!("fit the type “{}”", c.name),
                };
                (must, reason)
            }
            (_, Some(b)) => {
                let Err(reason) = b.check(value, folder) else {
                    return Ok(());
                };
                (format!("be {}", b.must_be), reason)
            }
            (_, None) => return Err(NOT_KNOWN.to_string()),
        };
        match reason.is_empty() {
            true => Err(format!("must {must}.")),
            false => Err(format!("must {must}. {reason}")),
        }
    }

    /// `check` for a computer that only asks for the run, or a window
    /// before it does. The computer that runs the command has the last
    /// word, so what this one can't judge is left to it: a type from a
    /// newer version, a pattern this version can't read, and where a path
    /// leads on that computer's disk.
    pub fn check_asking(&self, value: &str) -> Result<(), String> {
        match self.judged_here() {
            true => self.check(value, None),
            false => Ok(()),
        }
    }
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

/// The first of `line`'s inputs whose value in `env` doesn't fit its type.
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
    command_inputs::inputs(line).into_iter().find_map(|input| {
        let kind = of(types, &input.var).filter(|k| k.files().is_none())?;
        let value = env.iter().find(|(var, _)| *var == input.var);
        let value = value.map_or("", |(_, v)| v.as_str());
        let why = kind.check(value, folder).err()?;
        Some(Problem { input, why })
    })
}

/// `problem` as a computer that only asks for the run sees it
/// (`InputType::check_asking`).
pub fn asking_problem(
    types: &[TypedInput],
    line: &str,
    env: &[(String, String)],
) -> Option<Problem> {
    if too_many(types) {
        return None;
    }
    command_inputs::inputs(line).into_iter().find_map(|input| {
        let kind = of(types, &input.var).filter(|k| k.files().is_none())?;
        let value = env.iter().find(|(var, _)| *var == input.var);
        let value = value.map_or("", |(_, v)| v.as_str());
        let why = kind.check_asking(value).err()?;
        Some(Problem { input, why })
    })
}

/// `types` as a command with this text keeps them: one for each input the
/// text still has, in its order. Any text is what an input is without a
/// type, so it is not kept as one.
pub fn for_line(types: &[TypedInput], line: &str) -> Vec<TypedInput> {
    command_inputs::inputs(line)
        .into_iter()
        .filter_map(|input| types.iter().find(|t| t.var == input.var))
        .filter(|t| t.kind != InputType::builtin(TEXT))
        .cloned()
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
