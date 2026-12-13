//! The commands paired computers run for this one, as the control API
//! lists them and as a program names the one to run.

use super::http::Reply;
use super::run_files;
use crate::command_inputs::{self, PREFIX};
use crate::input_types::{self, Files, InputType};
use crate::model::InstanceId;
use crate::protocol::RemoteCommand;
use crate::remote_commands::{MAX_INPUT_BYTES, PULL_FILES};
use crate::run_files::Local;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::time::Duration;

/// How long one paired computer gets to say what it runs for this one.
pub const ASK_WAIT: Duration = Duration::from_secs(5);

/// How long a computer that didn't answer is left alone by a run that asks
/// every computer. Asked each time, one that is switched off would hold up
/// every run by name for as long as it is given to answer.
pub const LEFT_ALONE: Duration = Duration::from_secs(60);

/// A command and the paired computer that runs it for this one.
#[derive(Clone, Debug, PartialEq)]
pub struct Offered {
    pub computer: InstanceId,
    pub computer_name: String,
    pub command: RemoteCommand,
}

/// The command a program asks to run, as it names it.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub command: String,
    pub computer: Option<String>,
    pub project: Option<String>,
}

impl Want {
    /// Whether one computer answers for it: the command is given by its
    /// id, or the computer is said. A bare name can be another's too.
    pub fn of_one_computer(&self) -> bool {
        self.computer.is_some() || uuid::Uuid::parse_str(self.command.trim()).is_ok()
    }
}

/// One entry of the list: what a program needs to choose the command
/// and to run it, down to what each input takes.
pub fn listed(o: &Offered) -> Value {
    let c = &o.command;
    let inputs: Vec<Value> = command_inputs::inputs(&c.line)
        .into_iter()
        .map(|i| {
            let kind = input_types::type_of(&c.input_types, &i.var);
            let mut input = json!({
                "name": i.var,
                "label": i.label,
                "type": kind.id(),
                "type_name": kind.name(),
                "accepts": kind.accepts(),
                "valid": kind.valid(),
                "invalid": kind.invalid(),
            });
            // The rule itself, for a program that checks before it asks.
            if let InputType::Custom(custom) = &kind {
                input["pattern"] = json!(custom.pattern);
                input["ignore_case"] = json!(custom.ignore_case);
                input["several_lines"] = json!(custom.several_lines);
                input["allow_empty"] = json!(custom.allow_empty);
            }
            // The limits, for a program that gathers the files first.
            if let Some(takes) = kind.files() {
                let most = match takes {
                    Files::One => 1,
                    Files::Any => crate::run_files::MAX_FILES,
                };
                input["max_files"] = json!(most);
                input["max_bytes"] = json!(crate::run_files::MAX_BYTES);
            }
            input
        })
        .collect();
    let mut entry = json!({
        "id": c.id,
        "name": c.label,
        "description": c.description,
        "command": c.line,
        "inputs": inputs,
        "computer": o.computer_name,
        "computer_id": o.computer,
        "project": c.project_name,
        "project_id": c.project,
        "runs_on": c.os.name(),
    });
    // There only for a command the app has built in, which has no text.
    if let Some(builtin) = &c.builtin {
        entry["builtin"] = json!(builtin);
        // What it sends as its description is for a version that doesn't
        // know the command.
        if builtin == crate::remote_commands::PUSH_FILES {
            entry["description"] = json!(format!(
                "Pushes files from the matching local project to `{}` on {}. Replaces changed files and removes files missing here, without a preview. Takes no inputs.",
                c.project_name, o.computer_name
            ));
        } else if builtin == PULL_FILES {
            entry["description"] = json!(format!(
                "Pulls the files of `{}` from {} into the project's folders on this \
                 computer, which end up like the ones there: what differs here is replaced, \
                 and what only this computer has is removed. It runs nothing and takes no \
                 inputs.",
                c.project_name, o.computer_name
            ));
        }
    }
    entry
}

/// Whether `given` names the thing called `name` with id `id`: by the id,
/// or by the name as it reads, whatever its case (`plain::same`). What
/// reads as an id is taken as one and nothing else, so a command another
/// computer names after this one's id never answers to it.
pub fn names(given: &str, name: &str, id: uuid::Uuid) -> bool {
    let given = given.trim();
    match uuid::Uuid::parse_str(given) {
        Ok(asked) => asked == id,
        Err(_) => crate::plain::same(given, name),
    }
}

/// The one command `want` names, or what to tell the program instead.
pub fn pick<'a>(all: &'a [Offered], want: &Want) -> Result<&'a Offered, Reply> {
    let fits = |o: &&Offered| {
        let c = &o.command;
        let on = |given: &String| names(given, &o.computer_name, o.computer);
        let within = |given: &String| names(given, &c.project_name, c.project);
        names(&want.command, &c.label, c.id)
            && want.computer.as_ref().is_none_or(on)
            && want.project.as_ref().is_none_or(within)
    };
    let found: Vec<&Offered> = all.iter().filter(fits).collect();
    let name = want.command.trim();
    match found[..] {
        [one] => Ok(one),
        [] => {
            let on = want.computer.as_ref().map(|c| format!(" on `{c}`"));
            let within = want.project.as_ref().map(|p| format!(" in `{p}`"));
            Err(Reply::error(
                404,
                format!(
                    "No paired computer runs a command named `{name}`{}{} for this computer. \
                     GET /v1/commands lists the ones there are.",
                    on.unwrap_or_default(),
                    within.unwrap_or_default()
                ),
            ))
        }
        _ => {
            let each: Vec<String> = found
                .iter()
                .map(|o| format!("on {} in `{}`", o.computer_name, o.command.project_name))
                .collect();
            let (last, rest) = each.split_last().expect("several were found");
            Err(Reply::error(
                409,
                format!(
                    "`{name}` is the name of {} commands: {}, and {last}. Add \"computer\" or \
                     \"project\" to say which, or give the command's id.",
                    found.len(),
                    rest.join(", ")
                ),
            ))
        }
    }
}

/// What a program gave for a run's inputs.
#[derive(Debug, PartialEq)]
pub struct Given {
    /// The value for each input of the command, by variable; "" for one
    /// that takes files.
    pub values: Vec<(String, String)>,
    /// The files for the inputs that take them, looked at already.
    pub files: Vec<Local>,
}

/// The value for each input of `c`, by variable, from what the program
/// gave. Checked here first so a slip is said at once, in the program's
/// own terms; the computer that runs the command checks again.
pub fn inputs_for(c: &RemoteCommand, given: &Map<String, Value>) -> Result<Given, Reply> {
    let asked = command_inputs::inputs(&c.line);
    let label = &c.label;
    let bare = |name: &str| name.strip_prefix(PREFIX).unwrap_or(name).to_string();
    let any_case = |name: &str| bare(&name.to_uppercase());
    let mut values: Vec<(String, String)> = Vec::new();
    let mut files: Vec<(String, Vec<PathBuf>)> = Vec::new();
    let mut named: Vec<(&str, &str)> = Vec::new();
    for (name, value) in given {
        let name = name.trim();
        // With or without the prefix. As written first: to a shell
        // `INPUT_Tag` and `INPUT_TAG` are two variables. Then in any case,
        // if that still means one input.
        let exact = asked.iter().find(|i| bare(&i.var) == bare(name));
        let close: Vec<&command_inputs::Input> = asked
            .iter()
            .filter(|i| any_case(&i.var) == any_case(name))
            .collect();
        let input = match (exact, &close[..]) {
            (Some(input), _) | (None, &[input]) => input,
            (None, []) => {
                let vars: Vec<&str> = asked.iter().map(|i| i.var.as_str()).collect();
                let takes = match vars.is_empty() {
                    true => "It takes no inputs.".to_string(),
                    false => format!("Its inputs: {}.", vars.join(", ")),
                };
                return Err(Reply::error(
                    400,
                    format!("`{label}` has no input named `{name}`. {takes}"),
                ));
            }
            (None, several) => {
                let vars: Vec<&str> = several.iter().map(|i| i.var.as_str()).collect();
                return Err(Reply::error(
                    400,
                    format!(
                        "`{label}` has several inputs that `{name}` could be: {}. Name the \
                         one you mean exactly.",
                        vars.join(", ")
                    ),
                ));
            }
        };
        if let Some((_, earlier)) = named.iter().find(|(var, _)| *var == input.var) {
            return Err(Reply::error(
                400,
                format!(
                    "{} is given twice, as `{earlier}` and `{name}`. Give it once.",
                    input.var
                ),
            ));
        }
        named.push((&input.var, name));
        if let Some(takes) = input_types::type_of(&c.input_types, &input.var).files() {
            files.push((
                input.var.clone(),
                run_files::paths_in(value, &input.var, takes)?,
            ));
            values.push((input.var.clone(), String::new()));
            continue;
        }
        let Some(text) = value.as_str() else {
            return Err(Reply::error(
                400,
                format!("The value for {} must be a string.", input.var),
            ));
        };
        if text.len() > MAX_INPUT_BYTES {
            return Err(Reply::error(
                400,
                format!(
                    "The value for {} is over 16 KiB, the most an input takes. Send a shorter one.",
                    input.var
                ),
            ));
        }
        values.push((input.var.clone(), text.to_string()));
    }
    let values = command_inputs::values_for(&c.line, &values).map_err(|missing| {
        let kind = input_types::type_of(&c.input_types, &missing.var);
        if let Some(takes) = kind.files() {
            return run_files::missing(label, &missing.var, takes);
        }
        Reply::error(
            400,
            format!(
                "`{label}` needs a value for {}. Give it under \"inputs\".",
                missing.var
            ),
        )
    })?;
    // As the one asking: the computer that runs the command has the last
    // word, and follows a path on its own disk.
    if let Some(p) = input_types::asking_problem(&c.input_types, &c.line, &values) {
        return Err(Reply::error(
            400,
            format!(
                "The value for {} {} GET /v1/commands lists what each input takes.",
                p.input.var, p.why
            ),
        ));
    }
    let files = run_files::gathered(c, &files)?;
    Ok(Given { values, files })
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "typed_tests.rs"]
mod typed_tests;
