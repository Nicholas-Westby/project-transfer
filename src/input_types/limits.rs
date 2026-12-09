//! What stops a command with typed inputs whatever values it is given,
//! and with it the one question a computer asks before it runs anything.

use super::{TypedInput, problem};
use crate::command_inputs::{self, Input};
use std::path::Path;

/// More inputs with a type than a command a person writes has. A command
/// can come from a paired computer, and reading a pattern can take long
/// enough that a great many would hold this computer up: past this many
/// none is read, and the command doesn't run here.
pub const MAX_TYPED_INPUTS: usize = 64;

const TOO_MANY: &str = "More than 64 of this command's inputs have a type, which is more than \
    Project Transfer checks. Give fewer of them a type.";

/// Whether these are more types than this computer reads.
pub fn too_many(types: &[TypedInput]) -> bool {
    types.len() > MAX_TYPED_INPUTS
}

/// Why a run of `line` with the values in `env` can't start on this
/// computer, in a sentence that names an input but never its value.
/// `folder` is where the command runs.
pub fn refusal(
    types: &[TypedInput],
    line: &str,
    env: &[(String, String)],
    folder: Option<&Path>,
) -> Option<String> {
    let whole = unfit(types, line);
    whole.or_else(|| problem(types, line, env, folder).map(|p| p.to_string()))
}

/// Why the command can't run on this computer whatever its values.
pub fn unfit(types: &[TypedInput], line: &str) -> Option<String> {
    if too_many(types) {
        return Some(TOO_MANY.to_string());
    }
    match cfg!(windows) {
        true => written_two_ways(types, &command_inputs::inputs(line)),
        false => None,
    }
}

/// PowerShell reads names in any case, so two inputs whose names differ
/// only in that are one variable to it, and both get the value of the
/// later one. With a type on either, a value its type never saw would
/// reach it.
fn written_two_ways(types: &[TypedInput], asked: &[Input]) -> Option<String> {
    let typed = |i: &Input| types.iter().any(|t| t.var == i.var);
    asked.iter().enumerate().find_map(|(n, a)| {
        let later = &asked[n + 1..];
        let b = later.iter().find(|b| a.var.eq_ignore_ascii_case(&b.var))?;
        (typed(a) || typed(b)).then(|| {
            format!(
                "`{}` and `{}` are one input to PowerShell, which reads names in any case, \
                 and one of them has a type. Write the name one way in the command's text.",
                a.var, b.var
            )
        })
    })
}

#[cfg(test)]
#[path = "limits_tests.rs"]
mod tests;
