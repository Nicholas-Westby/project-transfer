//! Types a person makes in Settings: a pattern a value must fit, with the
//! three things a pattern alone leaves open settled by a tick each. Unless
//! ticked otherwise, upper and lower case differ, a value is one line, and
//! it can't be empty.

use super::checks::{LINE_ENDS, lines, no_answer};
use super::{odd, pattern};
use serde::{Deserialize, Serialize};

pub type InputTypeId = uuid::Uuid;

pub const MAX_NAME_CHARS: usize = 60;
/// Of each kind, fitting and not.
pub const MAX_EXAMPLES: usize = 10;
pub const MAX_EXAMPLE_CHARS: usize = 200;
/// More than anyone keeps track of, and it bounds what a settings file holds.
pub const MAX_CUSTOM_TYPES: usize = 100;

/// A part this version doesn't know makes the whole type unreadable
/// (`InputType::Newer`): it may be a rule added later, and reading the
/// type without it would let through what it refuses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomType {
    /// Tells it apart from every other, so a command that uses it follows
    /// it through a change of name or pattern.
    pub id: InputTypeId,
    pub name: String,
    /// A regular expression the whole of a value must fit.
    pub pattern: String,
    #[serde(default)]
    pub ignore_case: bool,
    /// A value may have several lines, and then each must fit on its own.
    #[serde(default)]
    pub several_lines: bool,
    /// An empty value fits, whatever the pattern makes of one.
    #[serde(default)]
    pub allow_empty: bool,
    /// Values that fit, to show whoever fills one in.
    #[serde(default)]
    pub valid: Vec<String>,
    /// Values that don't.
    #[serde(default)]
    pub invalid: Vec<String>,
}

impl CustomType {
    /// Whether `value` fits. The error is what is wrong with it in a
    /// sentence, or nothing when all there is to say is that it doesn't
    /// fit the pattern. It never repeats the value.
    pub fn check(&self, value: &str) -> Result<(), String> {
        match no_answer(value) {
            None => {}
            Some(why) if !self.allow_empty => return Err(why.into()),
            Some(_) if value.is_empty() => return Ok(()),
            // The pattern says which blanks fit.
            Some(_) => {}
        }
        let several = value.contains(LINE_ENDS);
        if several && !self.several_lines {
            return Err("It has more than one line.".into());
        }
        let Ok(re) = pattern::read(&self.pattern, self.ignore_case) else {
            return Err("The type's pattern can't be read, so nothing fits it.".into());
        };
        let fits = |line: &str| match re.is_match(line) {
            true => Ok(()),
            false => Err(String::new()),
        };
        let lines = lines(value);
        let Some(at) = lines.iter().position(|line| fits(line).is_err()) else {
            return Ok(());
        };
        let why = odd::reason(lines[at], fits);
        Err(match several {
            true => format!("Line {} does not fit. {why}", at + 1)
                .trim_end()
                .into(),
            false => why,
        })
    }

    /// Whether this version can read the pattern, and so tell what fits.
    pub fn readable(&self) -> bool {
        pattern::read(&self.pattern, self.ignore_case).is_ok()
    }

    /// The rule in full, for whoever fills a value in.
    pub fn accepts(&self) -> String {
        self.rule(&self.pattern)
    }

    /// The rule with the pattern in backticks, where those set it in mono.
    /// A pattern with a backtick of its own, which would end the mono
    /// early, is left as it is.
    pub fn marked(&self) -> String {
        match self.pattern.contains('`') {
            true => self.accepts(),
            false => self.rule(&format!("`{}`", self.pattern)),
        }
    }

    fn rule(&self, pattern: &str) -> String {
        let case = match self.ignore_case {
            true => "upper and lower case alike",
            false => "upper and lower case told apart",
        };
        let rest = match (self.several_lines, self.allow_empty) {
            (false, false) => "One line, not empty.",
            (false, true) => "One line, or nothing at all.",
            (true, false) => "Several lines are fine when each fits, but it can't be empty.",
            (true, true) => "Several lines are fine when each fits, and so is nothing at all.",
        };
        format!("Text that fits the pattern {pattern}, {case}. {rest}")
    }

    /// As saved: without stray spaces, blank examples or the same example
    /// twice.
    pub fn tidied(&self) -> CustomType {
        let tidy = |list: &[String]| {
            let mut kept: Vec<String> = Vec::new();
            for e in list.iter().map(|e| e.trim()).filter(|e| !e.is_empty()) {
                if !kept.iter().any(|k| k == e) {
                    kept.push(e.to_string());
                }
            }
            kept
        };
        CustomType {
            name: self.name.trim().to_string(),
            pattern: tidy_pattern(&self.pattern),
            valid: tidy(&self.valid),
            invalid: tidy(&self.invalid),
            ..self.clone()
        }
    }
}

/// The pattern without the spaces around it, which come with pasting. A
/// space, a tab or a line break it wrote out at its end, after a
/// backslash, is part of it, and stays the character it is.
fn tidy_pattern(pattern: &str) -> String {
    let from_start = pattern.trim_start();
    let tidy = from_start.trim_end();
    let slashes = tidy.chars().rev().take_while(|c| *c == '\\').count();
    let written_out = from_start[tidy.len()..].chars().next();
    match written_out.filter(|_| slashes % 2 == 1) {
        Some(kept) => format!("{tidy}{kept}"),
        None => tidy.to_string(),
    }
}

#[cfg(test)]
#[path = "custom_tests.rs"]
pub(super) mod tests;
