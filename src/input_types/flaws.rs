//! What keeps a custom type from being saved, each flaw with the part of
//! the type it is about, so an editor can say it where it is fixed.

use super::builtin::BUILTINS;
use super::custom::{CustomType, MAX_EXAMPLE_CHARS, MAX_EXAMPLES, MAX_NAME_CHARS};
use super::pattern::{self, Unreadable};
use crate::plain::caseless;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Name,
    Pattern,
    /// The values listed as fitting.
    Fits,
    /// The values listed as not fitting.
    Misfits,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flaw {
    pub part: Part,
    /// Something isn't filled in yet, which an editor needn't say before
    /// its user has tried to save.
    pub missing: bool,
    /// What is wrong and what to do.
    pub say: String,
}

impl CustomType {
    /// What has to change before it can be saved beside `others`.
    pub fn flaws(&self, others: &[CustomType]) -> Vec<Flaw> {
        // Judged as it would be saved, so a space after the pattern is not
        // held against its examples.
        let t = self.tidied();
        let mut found = Vec::new();
        let mut flaw = |part, missing, say: String| found.push(Flaw { part, missing, say });
        let name = t.name.as_str();
        let same = |other: &str| caseless(other.trim()) == caseless(name);
        if name.is_empty() {
            flaw(Part::Name, true, "Give the type a name.".into());
        } else if name.chars().count() > MAX_NAME_CHARS {
            let say = format!("The name is longer than {MAX_NAME_CHARS} characters. Shorten it.");
            flaw(Part::Name, false, say);
        } else if let Some(o) = others.iter().find(|o| o.id != t.id && same(&o.name)) {
            let other = o.name.trim();
            let say = format!("Another type is called “{other}”. Choose a different name.");
            flaw(Part::Name, false, say);
        } else if let Some(b) = BUILTINS.iter().find(|b| same(b.name)) {
            let say = format!(
                "“{}” is one of the app's own types. Choose a different name.",
                b.name
            );
            flaw(Part::Name, false, say);
        }
        let readable = match t.pattern_flaw() {
            Some((missing, say)) => {
                flaw(Part::Pattern, missing, say);
                false
            }
            None => true,
        };
        if readable && pattern::sets_case(&t.pattern) {
            let say = "The pattern turns upper and lower case on or off itself, with `(?i)` or \
                       the like. Take that out and use the tick below.";
            flaw(Part::Pattern, false, say.into());
        }
        if t.valid.is_empty() {
            let say = "Add a value that fits, so whoever fills this in sees what to type.";
            flaw(Part::Fits, true, say.into());
        }
        for (list, part) in [(&t.valid, Part::Fits), (&t.invalid, Part::Misfits)] {
            let fitting = part == Part::Fits;
            let (many, one) = match fitting {
                true => ("fit", "fits"),
                false => ("don't fit", "doesn't fit"),
            };
            if list.len() > MAX_EXAMPLES {
                let say =
                    format!("There are more than {MAX_EXAMPLES} values that {many}. Remove some.");
                flaw(part, false, say);
            }
            if list.iter().any(|e| e.chars().count() > MAX_EXAMPLE_CHARS) {
                let say = format!(
                    "A value that {one} is longer than {MAX_EXAMPLE_CHARS} characters. Shorten it."
                );
                flaw(part, false, say);
                continue;
            }
            for e in list {
                let say = match (readable, fitting, t.check(e).is_ok()) {
                    (true, true, false) => {
                        format!("“{e}” is listed as fitting, but the pattern refuses it.")
                    }
                    (true, false, true) => {
                        format!("“{e}” is listed as not fitting, but the pattern takes it.")
                    }
                    _ => continue,
                };
                flaw(part, false, say);
            }
        }
        found
    }

    /// The flaws as sentences, in the order of the type's parts.
    pub fn problems(&self, others: &[CustomType]) -> Vec<String> {
        self.flaws(others).into_iter().map(|f| f.say).collect()
    }

    /// Why the pattern can't be used, and whether only because none is
    /// written yet.
    fn pattern_flaw(&self) -> Option<(bool, String)> {
        if self.pattern.is_empty() {
            return Some((true, "Write a pattern for values to fit.".to_string()));
        }
        let say = match pattern::read(&self.pattern, self.ignore_case) {
            Ok(_) => return None,
            Err(Unreadable::TooLong) => {
                "The pattern is longer than 1,000 characters. Shorten it.".to_string()
            }
            Err(Unreadable::TooMuch) => {
                "The pattern asks for more than the app will work out. Make it simpler.".to_string()
            }
            Err(Unreadable::Syntax(why)) => format!("The pattern can't be read: {why}."),
        };
        Some((false, say))
    }
}

#[cfg(test)]
#[path = "flaws_tests.rs"]
mod tests;
