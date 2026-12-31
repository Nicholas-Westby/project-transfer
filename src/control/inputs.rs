//! The values and the files a program gives for a run, matched to the
//! inputs of the command, or of each step of a chain. Checked here first so
//! a slip is said at once, in the program's own terms; the computer that
//! runs the command checks again.

use super::http::Reply;
use super::run_files;
use crate::chain;
use crate::command_inputs::{self, PREFIX};
use crate::input_types::{self, InputType, TypedInput};
use crate::protocol::RemoteCommand;
use crate::remote_commands::MAX_INPUT_BYTES;
use crate::run_files::Local;
use serde_json::{Map, Value};
use std::path::PathBuf;

/// What a program gave for a run's inputs.
#[derive(Debug, PartialEq)]
pub struct Given {
    /// The value for each input of the command, by variable; "" for one
    /// that takes files. For a chain, by step and variable.
    pub values: Vec<(String, String)>,
    /// The files for the inputs that take them, looked at already.
    pub files: Vec<Local>,
}

/// An input that a run asks for.
struct Asked {
    /// What the run calls it: "INPUT_TAG", or "2.1.INPUT_TAG" for a step of
    /// a chain.
    key: String,
    /// The number of its step, or "" for a command's.
    step: String,
    var: String,
    kind: InputType,
    /// Whether this computer may hold a value to `kind`. With more types
    /// than a command may have, the one that runs it says so.
    judged: bool,
}

/// What every step of `c` asks for, in the order they run.
fn asked(c: &RemoteCommand) -> Vec<Asked> {
    let of = |step: &str, line: &str, types: &[TypedInput]| {
        let inputs = command_inputs::inputs(line).into_iter();
        let asked = inputs.map(|i| Asked {
            key: match step {
                "" => i.var.clone(),
                _ => chain::key(step, &i.var),
            },
            step: step.to_string(),
            kind: input_types::type_of(types, &i.var),
            judged: !input_types::too_many(types),
            var: i.var,
        });
        asked.collect::<Vec<_>>()
    };
    match &c.chain {
        None => of("", &c.line, &c.input_types),
        Some(outline) => {
            let steps = outline.chain.numbered().into_iter();
            steps
                .flat_map(|(n, s)| of(&n, &s.command.line, &s.command.input_types))
                .collect()
        }
    }
}

/// The inputs that `name` means: with or without the prefix, as written
/// first, as to a shell `INPUT_Tag` and `INPUT_TAG` are two variables, and
/// then in any case, if that still means one variable. In a chain, every
/// step that asks for it, unless `name` says which.
fn meant<'a>(label: &str, asked: &'a [Asked], name: &str) -> Result<Vec<&'a Asked>, Reply> {
    let (step, var) = match name.rsplit_once('.') {
        Some((step, var)) if !step.is_empty() => (Some(step), var),
        _ => (None, name),
    };
    let bare = |name: &str| name.strip_prefix(PREFIX).unwrap_or(name).to_string();
    let any_case = |name: &str| bare(&name.to_uppercase());
    let of_step = || asked.iter().filter(|i| step.is_none_or(|s| s == i.step));
    let exact: Vec<&Asked> = of_step().filter(|i| bare(&i.var) == bare(var)).collect();
    if !exact.is_empty() {
        return Ok(exact);
    }
    let close: Vec<&Asked> = of_step()
        .filter(|i| any_case(&i.var) == any_case(var))
        .collect();
    let keys = |of: &[&Asked]| {
        let keys: Vec<&str> = of.iter().map(|i| i.key.as_str()).collect();
        keys.join(", ")
    };
    match close.first() {
        None => {
            let takes = match asked.is_empty() {
                true => "It takes no inputs.".to_string(),
                false => format!("Its inputs: {}.", keys(&asked.iter().collect::<Vec<_>>())),
            };
            Err(Reply::error(
                400,
                format!("`{label}` has no input named `{name}`. {takes}"),
            ))
        }
        Some(first) if close.iter().all(|i| i.var == first.var) => Ok(close),
        Some(_) => Err(Reply::error(
            400,
            format!(
                "`{label}` has several inputs that `{name}` could be: {}. Name the one you \
                 mean exactly.",
                keys(&close)
            ),
        )),
    }
}

/// The value for each input of `c` from what the program gave.
pub fn inputs_for(c: &RemoteCommand, given: &Map<String, Value>) -> Result<Given, Reply> {
    let asked = asked(c);
    let label = &c.label;
    let mut values: Vec<(String, String)> = Vec::new();
    let mut files: Vec<(String, Vec<PathBuf>)> = Vec::new();
    let mut named: Vec<(&str, &str)> = Vec::new();
    // Those that say which step first: what is given for every step goes
    // to the ones that were given nothing of their own.
    let of_one_step = |name: &str| name.contains('.');
    let mut each: Vec<(&str, &Value)> = given.iter().map(|(n, v)| (n.trim(), v)).collect();
    each.sort_by_key(|(name, _)| !of_one_step(name));
    for (name, value) in each {
        for input in meant(label, &asked, name)? {
            if let Some((_, earlier)) = named.iter().find(|(key, _)| *key == input.key) {
                if of_one_step(earlier) && !of_one_step(name) {
                    continue;
                }
                return Err(Reply::error(
                    400,
                    format!(
                        "{} is given twice, as `{earlier}` and `{name}`. Give it once.",
                        input.key
                    ),
                ));
            }
            named.push((&input.key, name));
            if let Some(takes) = input.kind.files() {
                let paths = run_files::paths_in(value, &input.key, takes)?;
                files.push((input.key.clone(), paths));
                values.push((input.key.clone(), String::new()));
            } else {
                values.push((input.key.clone(), text(value, &input.key)?));
            }
        }
    }
    let values = asked
        .iter()
        .map(|i| match values.iter().find(|(key, _)| *key == i.key) {
            Some(value) => Ok(value.clone()),
            None => Err(missing(label, i)),
        })
        .collect::<Result<Vec<_>, Reply>>()?;
    // As the one asking: the computer that runs the command has the last
    // word, and follows a path on its own disk.
    for (i, (_, value)) in asked.iter().zip(&values) {
        if i.judged
            && i.kind.files().is_none()
            && let Err(why) = i.kind.check_asking(value)
        {
            return Err(Reply::error(
                400,
                format!(
                    "The value for {} {why} GET /v1/commands?command=<its name or id> lists what \
                     each input takes.",
                    i.key
                ),
            ));
        }
    }
    let files = run_files::gathered(c, &files)?;
    Ok(Given { values, files })
}

fn text(value: &Value, key: &str) -> Result<String, Reply> {
    let Some(text) = value.as_str() else {
        return Err(Reply::error(
            400,
            format!("The value for {key} must be a string."),
        ));
    };
    if text.len() > MAX_INPUT_BYTES {
        return Err(Reply::error(
            400,
            format!(
                "The value for {key} is over 16 KiB, the most an input takes. Send a shorter one."
            ),
        ));
    }
    Ok(text.to_string())
}

fn missing(label: &str, i: &Asked) -> Reply {
    if let Some(takes) = i.kind.files() {
        return run_files::missing(label, &i.key, takes);
    }
    // An input is never left out, so that a program notices a new one.
    let or_none = match i.kind.needs_answer() {
        Some(false) => ", or \"\" to leave it empty",
        Some(true) | None => "",
    };
    Reply::error(
        400,
        format!(
            "`{label}` needs a value for {}. Give it under \"inputs\"{or_none}.",
            i.key
        ),
    )
}

#[cfg(test)]
#[path = "inputs_tests.rs"]
mod tests;
