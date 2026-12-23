//! Inputs that must have an answer. Most types take no empty value, so an
//! input of one needs an answer as it stands. The others can be told to
//! (`InputType::required`), and are then held to what every type that
//! needs an answer is: something in it that can be read.

use super::{CustomType, InputType, Kind};
use std::borrow::Cow;

impl InputType {
    /// This type for an input that must have an answer. One that takes no
    /// empty value stays as it is, so that computers with a version from
    /// before inputs could be required go on running it; so does one this
    /// version can't judge.
    pub fn required(self) -> InputType {
        match self.needs_answer() {
            Some(false) => InputType::Required(Box::new(self)),
            Some(true) | None => self,
        }
    }

    /// The type as a menu lists it, whether or not its input must have an
    /// answer.
    pub fn base(&self) -> &InputType {
        match self {
            InputType::Required(kind) => kind,
            kind => kind,
        }
    }

    /// This type with `base` in place of the one it has, and still for an
    /// input that must have an answer if it was. Also where `base` alone
    /// takes no empty value: a later change to it could, and nobody would
    /// have said that this input may be left out.
    pub fn with_base(&self, base: InputType) -> InputType {
        match self {
            InputType::Required(_) => InputType::Required(Box::new(base)),
            _ => base,
        }
    }

    /// Whether an input of this type can't be left empty. None for a type
    /// this version can't tell of.
    pub fn needs_answer(&self) -> Option<bool> {
        match self {
            InputType::Required(_) => Some(true),
            InputType::Custom(c) => Some(!c.allow_empty),
            InputType::Builtin(_) => {
                let kind = self.builtin_kind()?;
                Some(!matches!(kind, Kind::Text | Kind::Files))
            }
            InputType::Newer(_) => None,
        }
    }

    /// The rule of a type its user made in Settings, as this input's
    /// values are held to it.
    pub fn custom(&self) -> Option<Cow<'_, CustomType>> {
        match (self, self.base()) {
            (InputType::Required(_), InputType::Custom(c)) if c.allow_empty => {
                let held = CustomType {
                    allow_empty: false,
                    ..c.clone()
                };
                Some(Cow::Owned(held))
            }
            (_, InputType::Custom(c)) => Some(Cow::Borrowed(c)),
            _ => None,
        }
    }

    /// Whether this is any text that must have something in it.
    pub(super) fn some_text(&self) -> bool {
        matches!(self, InputType::Required(_)) && self.builtin_kind() == Some(Kind::Text)
    }
}

#[cfg(test)]
#[path = "required_tests.rs"]
mod tests;
