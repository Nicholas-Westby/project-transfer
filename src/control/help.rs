//! The instructions for the control API, shown in the app's Help to copy
//! for an AI assistant and served by the API itself: the whole text, any
//! part of it, and a short version that says which part has what. An
//! assistant given that one reads the parts as it needs them, and its
//! room goes to its work.

use super::http::Reply;
use super::query::{BRIEF, Query};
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
/// own go, `{file_sh}` where the file goes as a shell reads it,
/// `{topics}` where the words for its parts are listed, and `{types}`
/// where the app's own types of input are. Its
/// paragraphs are one line each, so that a terminal, an assistant and the
/// app's Help each wrap them to their own width.
const TEXT: &str = include_str!("help.md");
const SHORT: &str = include_str!("help_brief.md");

/// The parts of the text by the word that asks for each, which the short
/// version and the API's errors go by.
pub(super) const TOPICS: [(&str, &str); 14] = [
    ("connect", "Connect"),
    ("commands", "List the commands"),
    ("run", "Run a command"),
    ("files", "Send files with a run"),
    ("chains", "Run a chain"),
    ("transfer", "Compare, push and pull projects"),
    ("propose", "Propose commands"),
    ("groups", "Command groups"),
    ("ignores", "Ignore rules"),
    ("notify", "Send a notification"),
    ("scratchpad", "Scratchpad notes"),
    ("events", "Wait for commands and transfers"),
    ("types", "Input types"),
    ("more", "Good to know"),
];

/// What of the help a program asks for.
#[derive(Debug, PartialEq)]
pub enum Part {
    Whole,
    Short,
    /// The headings of the parts it names.
    Topics(Vec<&'static str>),
}

impl Part {
    /// What stands after the `?` of `/v1/help`.
    pub fn read(query: &str) -> Result<Part, Reply> {
        let query = Query::read(query, &["topic", BRIEF])?;
        let Some(topics) = query.get("topic") else {
            return Ok(match query.brief() {
                true => Part::Short,
                false => Part::Whole,
            });
        };
        let heading = |given: &str| {
            let mut all = TOPICS.iter();
            let found = all.find(|(word, _)| word.eq_ignore_ascii_case(given));
            found.map(|(_, heading)| *heading).ok_or_else(|| {
                let words: Vec<&str> = TOPICS.iter().map(|(word, _)| *word).collect();
                let all = words.join(", ");
                let why = format!("There is no topic `{given}`. The topics are {all}.");
                Reply::error(404, why)
            })
        };
        let given = topics.split(',').map(str::trim).filter(|t| !t.is_empty());
        let found: Vec<&'static str> = given.map(heading).collect::<Result<_, _>>()?;
        // Of commas alone.
        if found.is_empty() {
            heading(topics)?;
        }
        Ok(Part::Topics(found))
    }
}

/// The part of the help that `part` asks for.
pub fn part_of(part: &Part, info: &Info) -> String {
    match part {
        Part::Whole => instructions(info),
        Part::Short => in_short(info),
        Part::Topics(headings) => {
            let all = instructions(info);
            let sections = headings.iter().map(|h| section(&all, h));
            sections.collect::<Vec<_>>().join("\n")
        }
    }
}

/// The part of `text` under `heading`, with the heading.
fn section<'a>(text: &'a str, heading: &str) -> &'a str {
    let start = format!("## {heading}\n");
    let from = match text.starts_with(&start) {
        true => Some(0),
        false => text.find(&format!("\n{start}")).map(|at| at + 1),
    };
    let Some(from) = from else { return "" };
    let rest = &text[from..];
    let next = rest[start.len()..].find("\n## ");
    next.map_or(rest, |at| &rest[..start.len() + at + 1])
}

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

/// What there is and where to read on, which is all that an assistant has
/// to be given.
pub fn in_short(info: &Info) -> String {
    fill(SHORT, info)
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
    let topics: Vec<String> = TOPICS.iter().map(|(w, _)| format!("`{w}`")).collect();
    let topics = topics.join(", ");
    let fills = [
        ("{url}", info.url),
        ("{file}", file.as_str()),
        ("{file_sh}", quoted.as_str()),
        ("{computer}", info.computer),
        ("{topics}", topics.as_str()),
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
#[path = "help_topics_tests.rs"]
mod topics_tests;
#[cfg(test)]
#[path = "help_transfer_tests.rs"]
mod transfer_tests;
