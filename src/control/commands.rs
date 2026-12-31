//! The commands paired computers run for this one, as the control API
//! lists them and as a program names the one to run.

use super::chains;
use super::http::Reply;
pub use super::inputs::{Given, inputs_for};
use crate::command_inputs;
use crate::input_types::{self, Files, InputType};
use crate::model::InstanceId;
use crate::plain::caseless;
pub use crate::plain::names;
use crate::protocol::RemoteCommand;
use crate::remote_commands::{
    COMPARE_DESCRIPTION, COMPARE_PROJECT, PULL_FILES, PUSH_FILES, STATUS_DESCRIPTION,
    TRANSFER_STATUS, file_description,
};
use serde_json::{Value, json};
use std::collections::HashSet;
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
    let inputs: Vec<Value> = match &c.chain {
        Some(outline) => chains::inputs_listed(&outline.chain),
        None => command_inputs::inputs(&c.line)
            .iter()
            .map(|i| {
                input_listed(
                    &i.var,
                    &i.label,
                    &input_types::type_of(&c.input_types, &i.var),
                )
            })
            .collect(),
    };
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
    hide_script(&mut entry, &c.line);
    if c.gated {
        entry["gated"] = json!(true);
    }
    // There only for a chain, which has no text of its own.
    if let Some(outline) = &c.chain {
        entry["chain"] = chains::steps_listed(&outline.chain);
    }
    // There only for a command the app has built in.
    if let Some(builtin) = c.built_in() {
        entry["builtin"] = json!(builtin);
        if let Some(does) = built_in_does(o) {
            entry["description"] = json!(does);
        }
    }
    entry
}

/// What a command the app has built in does, with both computers named,
/// unless the other computer's user wrote a description of it.
fn built_in_does(o: &Offered) -> Option<String> {
    let c = &o.command;
    let (project, name) = (&c.project_name, &o.computer_name);
    let builtin = c.builtin.as_deref()?;
    let written = match builtin {
        COMPARE_PROJECT => c.description != COMPARE_DESCRIPTION,
        TRANSFER_STATUS => c.description != STATUS_DESCRIPTION,
        _ => file_description(c).is_some(),
    };
    if written && !c.description.is_empty() {
        return None;
    }
    Some(match builtin {
        PUSH_FILES => format!(
            "Pushes files from the matching project on this computer to `{project}` on {name}. \
             Replaces changed files there and removes files missing here, without a preview. \
             Takes no inputs."
        ),
        PULL_FILES => format!(
            "Pulls the files of `{project}` from {name} into the project's folders on this \
             computer, which end up like the ones there: what differs here is replaced, and what \
             only this computer has is removed. It runs nothing and takes no inputs."
        ),
        COMPARE_PROJECT => format!(
            "Lists paths that differ between the copies of `{project}` on this computer and \
             {name}, and checks the description. Each computer uses its own ignore rules. \
             Nothing is copied or deleted. Takes no inputs."
        ),
        TRANSFER_STATUS => format!(
            "Checks whether the copies of `{project}` on this computer and {name} differ, and \
             suggests a direction. It lists no files and copies nothing. Takes no inputs."
        ),
        _ => return None,
    })
}

pub(super) fn hide_script(entry: &mut Value, line: &str) {
    if crate::remote_commands::stands_in(line) {
        entry["command"] = Value::Null;
        entry["obfuscated"] = json!(true);
    }
}

/// The input `name`, which takes what `kind` does.
pub(super) fn input_listed(name: &str, label: &str, kind: &InputType) -> Value {
    let mut input = json!({
        "name": name,
        "label": label,
        "type": kind.id(),
        "type_name": kind.name(),
        // Null for a type this version can't tell of.
        "required": kind.needs_answer(),
        "accepts": kind.accepts(),
        "valid": kind.valid(),
        "invalid": kind.invalid(),
    });
    // The rule itself, for a program that checks before it asks.
    if let Some(custom) = kind.custom() {
        input["pattern"] = json!(custom.pattern);
        input["ignore_case"] = json!(custom.ignore_case);
        input["several_lines"] = json!(custom.several_lines);
        input["allow_empty"] = json!(custom.allow_empty);
    }
    // The limits, for a program that gathers the files first.
    if let Some(takes) = kind.files() {
        let most = match takes {
            Files::One => 1,
            Files::Any | Files::AtLeastOne => crate::run_files::MAX_FILES,
        };
        input["max_files"] = json!(most);
        input["max_bytes"] = json!(crate::run_files::MAX_BYTES);
    }
    input
}

/// Says that nothing on offer has these names.
pub fn none_such(command: Option<&str>, computer: Option<&str>, project: Option<&str>) -> Reply {
    let said = |given: Option<&str>, before: &str| {
        let said = given.map(|g| format!(" {before} `{}`", g.trim()));
        said.unwrap_or_default()
    };
    let named = said(command, "named");
    let (on, within) = (said(computer, "on"), said(project, "in"));
    Reply::error(
        404,
        format!(
            "No paired computer runs a command{named}{on}{within} for this computer. GET \
             /v1/commands?brief lists the ones there are."
        ),
    )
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
        [] => Err(none_such(
            Some(name),
            want.computer.as_deref(),
            want.project.as_deref(),
        )),
        _ => {
            let at = |o: &Offered| {
                (
                    caseless(&o.computer_name),
                    caseless(&o.command.project_name),
                )
            };
            // Only an id tells two apart that are in the same place.
            let mut places = HashSet::new();
            let alike = !found.iter().all(|o| places.insert(at(o)));
            let each: Vec<String> = found
                .iter()
                .map(|o| {
                    let place = format!("on {} in `{}`", o.computer_name, o.command.project_name);
                    match alike {
                        true => format!("{} {place}", o.command.id),
                        false => place,
                    }
                })
                .collect();
            let (last, rest) = each.split_last().expect("several were found");
            let way = match alike {
                true => "Give the id of one as \"command\".",
                false => "Add \"computer\" or \"project\" to say which, or give the command's id.",
            };
            Err(Reply::error(
                409,
                format!(
                    "`{name}` is the name of {} commands: {}, and {last}. {way}",
                    found.len(),
                    rest.join(", ")
                ),
            ))
        }
    }
}

#[cfg(test)]
#[path = "required_tests.rs"]
mod required_tests;
#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "typed_tests.rs"]
mod typed_tests;
