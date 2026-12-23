//! What stops a command with typed inputs whatever values it is given,
//! and with it the one question a computer asks before it runs anything.

use super::{InputType, TypedInput, problem, reading};
use crate::code_page::Fit;
use crate::command_inputs::{self, Input};
use crate::model::Os;
use std::path::Path;

/// More inputs with a type than a command a person writes has. A command
/// can come from a paired computer, and reading a pattern can take long
/// enough that a great many would hold this computer up: past this many
/// none is read, and the command doesn't run here.
pub const MAX_TYPED_INPUTS: usize = 64;

const TOO_MANY: &str = "More than 64 of this command's inputs have a type or are required, which \
    is more than Project Transfer checks. Make some of them optional text.";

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
                 and one of them has a type or is required. Write the name one way in the \
                 command's text.",
                a.var, b.var
            )
        })
    })
}

const QUOTE: &str = "can't hold a double quote: the computer that runs this command has Windows, \
    where PowerShell hands a program such a value in pieces, or without its quotes. Leave the \
    quotes out. For text that needs them, the command can take a file instead.";

const BACKSLASH: &str = "can't end with a backslash: the computer that runs this command has \
    Windows, where PowerShell can hand a program such a value joined to the argument after it. \
    Leave the last backslash out.";

/// What `cmd.exe` reads as its own in the command line of a `.cmd` or
/// `.bat` file: another command to run, a file to read or to write over,
/// and a variable of this computer's, which it fills in inside quotes too.
/// `!` names one only in a file that turns delayed expansion on, as many
/// do, and may find its other half in the next value or in the file.
pub const BATCH: [char; 6] = ['&', '|', '<', '>', '%', '!'];

fn batch(read: char) -> String {
    format!(
        "can't hold `{read}`: the computer that runs this command has Windows, where a `.cmd` \
         or `.bat` file that the command hands the value to would read it as an instruction, \
         not as text. Leave it out. For text that needs it, the command can take a file \
         instead."
    )
}

/// Why no program gets such a value whole from another computer on
/// Windows, as far as the value itself shows it.
fn as_typed(value: &str) -> Option<String> {
    if value.contains('"') {
        Some(QUOTE.to_string())
    } else if value.ends_with('\\') {
        Some(BACKSLASH.to_string())
    } else {
        value.chars().find(|c| BATCH.contains(c)).map(batch)
    }
}

/// `InputType::check_asking` for a value that goes to a computer with the
/// system `there`. What its code page makes of a character only that
/// computer can tell.
pub fn check_sent(kind: &InputType, value: &str, there: Os) -> Result<(), String> {
    kind.check_asking(value)?;
    match there {
        Os::Windows => as_typed(value).map_or(Ok(()), Err),
        Os::MacOs | Os::Linux => Ok(()),
    }
}

/// Why a value another computer gave can't go to a command on this one,
/// whatever its type takes, in a sentence that names the input and never
/// its value. None on a system other than Windows. `folder` is where the
/// command runs.
pub fn from_afar(
    types: &[TypedInput],
    line: &str,
    given: &[(String, String)],
    folder: Option<&Path>,
) -> Option<String> {
    let host = cfg!(windows).then_some(crate::code_page::ascii_for as Fit);
    unsent(host, types, line, given, folder)
}

/// Windows PowerShell 5.1, which runs commands on Windows, hands a value
/// to a program without minding its double quotes: one arrives as several
/// arguments, or as another value than the one its type was held to. A
/// backslash at the end of an argument with a space in it takes the quote
/// PowerShell closes it with, and so the next argument, and a script may
/// have put the space there. However a script quotes a value, it can't
/// keep either from happening, so such a value is turned away where
/// another computer chose it. Text that needs quotes, JSON among it, can
/// come as a file.
///
/// Windows runs a `.cmd` or `.bat` file through `cmd.exe`, which reads
/// the line PowerShell made for it as a script of its own, so a value
/// with one of `BATCH` in it would run a command or show a variable that
/// nobody offered. No script can keep that from happening either, and
/// nothing tells which of the programs a script names is such a file, so
/// these go the same way.
///
/// `host` says what a character becomes for a program that reads text in
/// the code page of a computer with Windows, and is None for any other:
/// what gets past these rules is read once more as such a program gets
/// it (`reading`).
pub(super) fn unsent(
    host: Option<Fit>,
    types: &[TypedInput],
    line: &str,
    given: &[(String, String)],
    folder: Option<&Path>,
) -> Option<String> {
    let fit = host?;
    command_inputs::inputs(line).into_iter().find_map(|input| {
        let (_, value) = given.iter().find(|(var, _)| *var == input.var)?;
        let kind = super::type_of(types, &input.var);
        // A file's value is a path this computer makes, and the name at its
        // end is held to as much (`run_files::batch_problem`).
        if kind.files().is_some() {
            return None;
        }
        match as_typed(value) {
            Some(why) => Some(format!("{} {why}", input.label)),
            None => reading::refusal(fit, &input.label, &kind, value, folder),
        }
    })
}

#[cfg(test)]
#[path = "limits_tests.rs"]
mod tests;
