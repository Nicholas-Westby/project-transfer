//! The instructions for the control API: one text, shown in the app's
//! Help to copy for an AI assistant and served by the API itself.

use crate::input_types::{BUILTINS, InputType};
use std::borrow::Cow;
use std::path::Path;

/// What the instructions say about this copy of the app.
pub struct Info<'a> {
    /// Where the API listens, such as `http://127.0.0.1:47821`.
    pub url: &'a str,
    /// The file with the address and the token.
    pub file: &'a Path,
    /// This computer's name in Project Transfer.
    pub computer: &'a str,
}

/// The text, with `{url}`, `{file}` and `{computer}` where this copy's
/// own go, `{file_sh}` where the file goes as a shell reads it, and
/// `{types}` where the app's own types of input are listed. Its
/// paragraphs are one line each, so that a terminal, an assistant and the
/// app's Help each wrap them to their own width.
const TEXT: &str = include_str!("help.md");

/// The app's own types, one to a line, each with what fits it and what
/// doesn't. Written from the types themselves, so the help can't tell a
/// program anything the checks don't do.
fn types() -> String {
    let lines: Vec<String> = BUILTINS
        .iter()
        .map(|b| {
            let about = InputType::builtin(b.id).described();
            format!("- `{}` ({}): {about}", b.id, b.name)
        })
        .collect();
    lines.join("\n")
}

/// Everything a program, or an assistant writing one, needs to use the
/// API. It names the file that holds the token, never the token.
pub fn instructions(info: &Info) -> String {
    fill(TEXT, info)
}

/// `text` with this copy's own in place of its placeholders.
fn fill(text: &str, info: &Info) -> String {
    // A Windows checkout can give the file CRLF line ends, which would
    // reach the API and the app's Help as they are.
    let text = if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n"))
    } else {
        Cow::Borrowed(text)
    };
    let file = info.file.display().to_string();
    // In single quotes a shell takes every character as it is, but for
    // the quote itself.
    let quoted = format!("'{}'", file.replace('\'', "'\\''"));
    let types = types();
    let fills = [
        ("{url}", info.url),
        ("{file}", file.as_str()),
        ("{file_sh}", quoted.as_str()),
        ("{computer}", info.computer),
        ("{types}", types.as_str()),
    ];
    // In one pass, so a name that holds a placeholder stays as typed.
    let mut out = String::with_capacity(text.len() + 256);
    let mut rest = &*text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match fills.iter().find(|(key, _)| rest.starts_with(key)) {
            Some((key, value)) => {
                out.push_str(value);
                rest = &rest[key.len()..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
#[path = "help_chain_tests.rs"]
mod chain_tests;
#[cfg(test)]
#[path = "help_groups_tests.rs"]
mod groups_tests;
#[cfg(test)]
#[path = "help_propose_tests.rs"]
mod propose_tests;
#[cfg(test)]
#[path = "help_pull_tests.rs"]
mod pull_tests;
#[cfg(test)]
#[path = "help_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "help_transfer_tests.rs"]
mod transfer_tests;
