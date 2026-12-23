//! A type as a file or another computer gets it. What this version can't
//! read is kept as it came (`InputType::Newer`), so that it reaches the
//! computers that can.

use super::{CustomType, InputType};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// The shapes this version reads and writes. `CustomType` refuses parts
/// it doesn't know, so a type with a rule added later is never read as
/// one without it.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Read {
    Builtin(String),
    Custom(CustomType),
    Required(Inner),
}

/// What an input that must have an answer can be of: nothing with more
/// around it, which no version writes.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Inner {
    Builtin(String),
    Custom(CustomType),
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Written<'a> {
    Builtin(&'a str),
    Custom(&'a CustomType),
    Required(&'a InputType),
}

impl Serialize for InputType {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            InputType::Builtin(id) => Written::Builtin(id).serialize(s),
            InputType::Custom(c) => Written::Custom(c).serialize(s),
            InputType::Required(kind) => Written::Required(kind).serialize(s),
            InputType::Newer(as_it_came) => as_it_came.serialize(s),
        }
    }
}

impl<'de> Deserialize<'de> for InputType {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<InputType, D::Error> {
        let as_it_came = Value::deserialize(d)?;
        let required = |kind| InputType::Required(Box::new(kind));
        Ok(match Read::deserialize(&as_it_came) {
            Ok(Read::Builtin(id)) => InputType::Builtin(id),
            Ok(Read::Custom(c)) => InputType::Custom(c),
            Ok(Read::Required(Inner::Builtin(id))) => required(InputType::Builtin(id)),
            Ok(Read::Required(Inner::Custom(c))) => required(InputType::Custom(c)),
            Err(_) => InputType::Newer(as_it_came),
        })
    }
}
