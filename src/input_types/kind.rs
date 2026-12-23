//! The type of an input: what a value given for it has to be, and what
//! whoever gives one is told about it.

use super::checks::no_answer;
use super::{Builtin, CustomType, Kind, find, words};
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputType {
    /// One of the app's own, by its id. Kept as written, so that a type a
    /// newer version added comes through this one whole. This version
    /// won't run a command with a type it doesn't know.
    Builtin(String),
    /// One its user made in Settings, whole.
    Custom(CustomType),
    /// Either of those for an input that must have an answer, where the
    /// type alone would take none (`InputType::required`). A version that
    /// doesn't know this runs no command with it.
    Required(Box<InputType>),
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
    /// As many as a run takes, and none only where the input doesn't need
    /// an answer.
    AtLeastOne,
    Any,
}

/// What a value is told that holds the character with the code zero,
/// which ends a value for every system.
const NUL: &str = "can't hold U+0000, a character that doesn't show and that no command can be \
    given. Remove it, or type the value again.";

/// What a value is told when this version can't judge its type.
const NOT_KNOWN: &str = "has a type this version of Project Transfer does not know. Update \
     Project Transfer on the computer that runs the command.";

impl InputType {
    pub fn builtin(id: &str) -> InputType {
        InputType::Builtin(id.to_string())
    }

    /// The app's own type this is, if this version has it.
    pub(super) fn known(&self) -> Option<&'static Builtin> {
        match self.base() {
            InputType::Builtin(id) => find(id),
            _ => None,
        }
    }

    /// Whether this version can tell what fits. It can't for a type a
    /// newer version added, or a pattern it can't read.
    pub fn judged_here(&self) -> bool {
        match self.base() {
            InputType::Custom(c) => c.readable(),
            _ => self.known().is_some(),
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
            Kind::Files if self.needs_answer() == Some(true) => Some(Files::AtLeastOne),
            Kind::Files => Some(Files::Any),
            _ => None,
        }
    }

    /// What the control API calls it.
    pub fn id(&self) -> &str {
        match self.base() {
            InputType::Builtin(id) => id,
            InputType::Custom(_) => "custom",
            // Never what that version calls it: it may be a custom type
            // with more to it, and `custom` promises the rule in parts.
            _ => "unknown",
        }
    }

    pub fn name(&self) -> String {
        if let Some(b) = self.known() {
            return b.name.to_string();
        }
        let theirs = match self.base() {
            InputType::Custom(c) => return c.name.clone(),
            InputType::Newer(v) => {
                let within = [&v["custom"], &v["required"]["custom"]];
                within.into_iter().find_map(|t| t["name"].as_str())
            }
            _ => None,
        };
        match theirs {
            Some(name) => format!("{name}, from a newer version"),
            None => "A type from a newer version".to_string(),
        }
    }

    /// The rule in full.
    pub fn accepts(&self) -> String {
        if let Some(c) = self.custom() {
            return c.accepts();
        }
        let rule = match self.known() {
            Some(_) if self.some_text() => {
                "Any text with something to read in it: not empty, and not only spaces or line \
                 breaks. It may have several lines."
            }
            Some(b) => b.accepts,
            None => "Only a newer version of Project Transfer knows what fits this.",
        };
        match self.files() {
            // The one rule that says how many in its first words.
            Some(Files::AtLeastOne) => rule.replacen("Any number of files", "One or more files", 1),
            _ => rule.to_string(),
        }
    }

    /// Values that fit.
    pub fn valid(&self) -> Vec<String> {
        match (self.custom(), self.known()) {
            (Some(c), _) => c.valid.clone(),
            (_, Some(b)) => b.valid.iter().map(|v| v.to_string()).collect(),
            _ => Vec::new(),
        }
    }

    /// Values that don't.
    pub fn invalid(&self) -> Vec<String> {
        match (self.custom(), self.known()) {
            (Some(c), _) => c.invalid.clone(),
            _ if self.some_text() => vec![String::new()],
            (_, Some(b)) => b.invalid.iter().map(|v| v.to_string()).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether a value may have line breaks.
    pub fn several_lines(&self) -> bool {
        match (self.base(), self.known()) {
            (InputType::Custom(c), _) => c.several_lines,
            (_, Some(b)) => b.several_lines(),
            _ => true,
        }
    }

    /// Whether `value` fits; see `Builtin::check` for `folder`. The error
    /// follows the input's name, as in "Count must be a whole number, such
    /// as 42. It is empty.", and never repeats the value, which may be a
    /// secret.
    pub fn check(&self, value: &str, folder: Option<&Path>) -> Result<(), String> {
        if value.contains('\0') {
            return Err(NUL.to_string());
        }
        let (must, reason) = if let Some(c) = self.custom() {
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
        } else if self.some_text() {
            let Some(reason) = no_answer(value) else {
                return Ok(());
            };
            // What it must be says already that it is empty.
            let reason = if value.is_empty() { "" } else { reason };
            ("not be left empty".to_string(), reason.to_string())
        } else if let Some(b) = self.known() {
            let Err(reason) = b.check(value, folder) else {
                return Ok(());
            };
            (format!("be {}", b.must_be), reason)
        } else {
            return Err(NOT_KNOWN.to_string());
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
