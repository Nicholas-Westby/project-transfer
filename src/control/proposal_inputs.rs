//! What an item of a proposal says of its command's inputs: the type each
//! takes, and which of them must have an answer.

use crate::command_inputs::PREFIX;
use crate::input_types::MAX_TYPED_INPUTS;
use crate::proposals::required_name;
use serde_json::{Map, Value};

/// Each input given a type, by its variable, with the type's name.
pub(super) fn inputs(given: &Map<String, Value>) -> Result<Vec<(String, String)>, String> {
    if given.len() > MAX_TYPED_INPUTS {
        return Err(format!(
            "It gives types to {} inputs, and a command has at most {MAX_TYPED_INPUTS}.",
            given.len()
        ));
    }
    let mut out = Vec::new();
    for (name, kind) in given {
        let var = match name.starts_with(PREFIX) {
            true => name.clone(),
            false => format!("{PREFIX}{name}"),
        };
        let rest = &var[PREFIX.len()..];
        let fine = |c: char| c.is_ascii_alphanumeric() || c == '_';
        if rest.is_empty() || !rest.chars().all(fine) || var.len() > 100 {
            return Err(format!(
                "\"inputs\" has `{}`, which isn't an input's name: the command names an input \
                 as $INPUT_NAME, with letters, digits and underscores.",
                name.chars().take(100).collect::<String>()
            ));
        }
        let kind = type_given(&var, kind)?;
        if out.iter().any(|(v, _)| *v == var) {
            return Err(format!("\"inputs\" gives {var} a type twice."));
        }
        out.push((var, kind));
    }
    Ok(out)
}

/// The name of the type `given` for the input `var`: a string, or an
/// object that can also say the input must have an answer.
fn type_given(var: &str, given: &Value) -> Result<String, String> {
    let (name, required) = match given {
        Value::Object(parts) => {
            let known = |k: &&String| ["type", "required"].contains(&k.as_str());
            if let Some(other) = parts.keys().find(|k| !known(k)) {
                return Err(format!(
                    "\"inputs\" gives {var} `{}`, which no input takes. Give it its \"type\", \
                     and \"required\" if it must have an answer.",
                    other.chars().take(100).collect::<String>()
                ));
            }
            let required = match parts.get("required") {
                None => false,
                Some(Value::Bool(required)) => *required,
                Some(_) => {
                    return Err(format!(
                        "\"inputs\" says of {var} whether it is required, and \"required\" is \
                         true or false."
                    ));
                }
            };
            (parts.get("type").and_then(Value::as_str), required)
        }
        name => (name.as_str(), false),
    };
    match name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) if required => Ok(required_name(name)),
        Some(name) => Ok(name.to_string()),
        None => Err(format!(
            "\"inputs\" gives {var} no type. Give the type's id, such as \"line\", or the name \
             of a type made on that computer, as a string, or \
             {{\"type\": \"text\", \"required\": true}} for an input that must have an answer."
        )),
    }
}
