//! What a proposed change makes of a command, how its text changes line
//! by line, and the hash that ties what the sheet showed to what is saved.

use super::Change;
use crate::command_text::CommandText;
use crate::input_types::{self, TypedInput};
use sha2::{Digest, Sha256};
use similar::{ChangeTag, TextDiff};
use std::time::Duration;

/// What `change` makes of `before`: its new parts in place of the old.
/// The types of the inputs it names are the ones it gives; the others
/// keep theirs, and go with an input the new text no longer has.
pub fn after(before: &CommandText, change: &Change) -> CommandText {
    let line = change.line.clone().unwrap_or_else(|| before.line.clone());
    let named = |t: &&TypedInput| change.types.iter().any(|c| c.var == t.var);
    let mut types: Vec<TypedInput> = before.types.iter().filter(|t| !named(t)).cloned().collect();
    types.extend(change.types.iter().cloned());
    CommandText {
        local: before.local.for_line(&line),
        confirm: before.confirm,
        minimum_s: before.minimum_s,
        label: change.label.clone().unwrap_or_else(|| before.label.clone()),
        description: change
            .description
            .clone()
            .unwrap_or_else(|| before.description.clone()),
        types: input_types::for_line(&types, &line),
        line,
    }
}

/// Stands for everything the sheet shows of a command, so that accepting
/// saves what was shown and nothing that changed after it was drawn.
pub fn shown_hash(text: &CommandText) -> String {
    let parts = (
        &text.label,
        &text.line,
        &text.description,
        &text.types,
        &text.local,
        text.minimum_s,
        text.confirm,
    );
    let bytes = serde_json::to_vec(&parts).unwrap_or_default();
    Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// How a line of a command's text fares in a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Same,
    Removed,
    Added,
}

/// Each line of `before` and `after` once, in order, marked by how it
/// fares: the way a person reads a change, a removed line first and what
/// takes its place after it.
pub fn line_marks(before: &str, after: &str) -> Vec<(Mark, String)> {
    // A last line without its end is the same line as one with it.
    let ended = |t: &str| match t.is_empty() || t.ends_with('\n') {
        true => t.to_string(),
        false => format!("{t}\n"),
    };
    let (before, after) = (ended(before), ended(after));
    let diff = TextDiff::configure()
        .timeout(Duration::from_millis(200))
        .diff_lines(&before, &after);
    diff.iter_all_changes()
        .map(|c| {
            let mark = match c.tag() {
                ChangeTag::Equal => Mark::Same,
                ChangeTag::Delete => Mark::Removed,
                ChangeTag::Insert => Mark::Added,
            };
            let text = c.value();
            let text = text.strip_suffix('\n').unwrap_or(text);
            (mark, text.to_string())
        })
        .collect()
}

#[cfg(test)]
#[path = "after_tests.rs"]
mod tests;
