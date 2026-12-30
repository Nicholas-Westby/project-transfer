//! Files that go with a run. The computer that asks for a run sends copies
//! of the files named for the command's file inputs, and the computer that
//! runs it keeps them in a folder of the run's own until the command ends.
//! Nothing a peer sends names a place on this computer: where a copy goes
//! is made here, and the command gets that path.

mod fill;
mod gather;
mod names;
pub mod preview;
mod previews;
mod space;
mod store;

pub use fill::{Copied, Unkept};
pub(crate) use fill::{Wanted, take};
pub use gather::{Local, gather, unchanged};
pub use names::{batch_problem, name_problem, reading_problem};
pub use preview::{Excerpt, Look, Preview, online};
pub use previews::Previews;
pub(crate) use space::free as free_room;
pub use store::{RunFolder, Store};

use crate::command_inputs;
use crate::input_types::{self, Files, TypedInput};
use crate::model::Os;
use crate::units;
use std::collections::BTreeMap;

/// The most files one run takes, whatever inputs they are for.
pub const MAX_FILES: usize = 100;
/// The most bytes they come to in all.
pub const MAX_BYTES: u64 = 1_000_000_000;
/// What the disk must still have free once a run's files are on it: the
/// command, and everything else on the computer, may need to write too.
pub const KEEP_FREE: u64 = 1_000_000_000;
/// The most all runs' files take on one computer at once. Runs of one
/// command take turns, so others can wait with theirs.
pub const MAX_WAITING: u64 = 4_000_000_000;
/// The folder in the data home that holds them.
pub const FOLDER: &str = "run-files";

/// An input of a command that takes files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileInput {
    pub var: String,
    /// What a run sheet calls it, such as "Screenshots".
    pub label: String,
    pub takes: Files,
    /// Its place among the command's inputs, from 1, which names its
    /// folder: short, for Windows, and two variables that differ only by
    /// case can't share one on a disk that ignores it.
    pub place: usize,
}

/// The inputs of a command with this text that take files.
pub fn file_inputs(line: &str, types: &[TypedInput]) -> Vec<FileInput> {
    let inputs = command_inputs::inputs(line).into_iter().enumerate();
    inputs
        .filter_map(|(n, i)| {
            let takes = input_types::type_of(types, &i.var).files()?;
            Some(FileInput {
                var: i.var,
                label: i.label,
                takes,
                place: n + 1,
            })
        })
        .collect()
}

/// Where the files for a run come from, as the computer that runs the
/// command sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Its own user chose them.
    Here,
    /// Another computer sends them, and is held to more.
    Afar,
}

/// Something wrong with the files for a run, for whoever named them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The input it is about; None for the run's files as a whole.
    pub var: Option<String>,
    /// A sentence or two, with what to do.
    pub text: String,
}

impl Problem {
    fn of(var: &str, text: impl Into<String>) -> Problem {
        Problem {
            var: Some(var.to_string()),
            text: text.into(),
        }
    }

    fn whole(text: impl Into<String>) -> Problem {
        Problem {
            var: None,
            text: text.into(),
        }
    }
}

/// The problems in a sentence or two each, with the input they are about.
/// The first few only: they go back to a peer, and into the activity and
/// the log, so they say no more than a person reads.
pub fn said(problems: &[Problem]) -> String {
    const MOST: usize = 10;
    let mut lines: Vec<String> = problems
        .iter()
        .take(MOST)
        .map(|p| match &p.var {
            Some(var) => format!("{var}: {}", p.text),
            None => p.text.clone(),
        })
        .collect();
    if problems.len() > MOST {
        lines.push(format!("And {} more.", problems.len() - MOST));
    }
    lines.join(" ")
}

/// More files than a run takes: said alone, and before anything else is
/// made of them, as a peer or a program chooses how many there are.
fn too_many(count: usize) -> Option<Problem> {
    (count > MAX_FILES).then(|| {
        Problem::whole(format!(
            "That is {count} files, and a run takes at most {MAX_FILES}."
        ))
    })
}

/// `text`, which a peer may have chosen, cut to what a sentence carries.
fn cut(text: &str) -> String {
    const MOST: usize = 60;
    match text.char_indices().nth(MOST) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_string(),
    }
}

/// One file as the rules below see it.
struct Named<'a> {
    var: &'a str,
    name: &'a str,
    size: u64,
    /// How a sentence names it: by its path where that is known.
    shown: String,
}

/// What both computers hold the files for a run to: how many each input
/// takes, their names on a computer that runs `os`, and how much they come
/// to. `given` says how many files were named for an input, which counts
/// those that couldn't be looked at.
fn rules(
    inputs: &[FileInput],
    files: &[Named],
    given: impl Fn(&str) -> usize,
    os: Os,
    origin: Origin,
) -> Vec<Problem> {
    if let Some(p) = too_many(files.len()) {
        return vec![p];
    }
    let mut found = Vec::new();
    let mut strays: Vec<&str> = Vec::new();
    for f in files {
        if !inputs.iter().any(|i| i.var == f.var) && !strays.contains(&f.var) {
            strays.push(f.var);
            found.push(Problem::of(
                &cut(f.var),
                "It doesn't take files, so none can be sent for it.",
            ));
        }
    }
    for input in inputs {
        let mine: Vec<&Named> = files.iter().filter(|f| f.var == input.var).collect();
        match (input.takes, given(&input.var)) {
            (Files::One, 0) => found.push(Problem::of(&input.var, "It needs a file.")),
            (Files::AtLeastOne, 0) => {
                found.push(Problem::of(&input.var, "It needs at least one file."));
            }
            (Files::One, n @ 2..) => found.push(Problem::of(
                &input.var,
                format!("It takes one file, and {n} were given."),
            )),
            _ => {}
        }
        for f in &mine {
            if let Some(why) = names::problem(f.name, os, origin) {
                found.push(Problem::of(
                    &input.var,
                    format!("{} {why}. Rename the file, then try again.", f.shown),
                ));
            }
            if f.size > MAX_BYTES {
                found.push(Problem::of(
                    &input.var,
                    format!(
                        "{} is {}, more than the {} a run takes.",
                        f.shown,
                        units::size(f.size),
                        units::size(MAX_BYTES)
                    ),
                ));
            }
        }
        found.extend(clashes(&input.var, &mine, os));
    }
    let bytes = files.iter().fold(0u64, |all, f| all.saturating_add(f.size));
    if bytes > MAX_BYTES && files.iter().all(|f| f.size <= MAX_BYTES) {
        found.push(Problem::whole(format!(
            "The files come to {}, more than the {} a run takes.",
            units::size(bytes),
            units::size(MAX_BYTES)
        )));
    }
    found
}

/// Files of one input whose copies would have one name in its folder.
fn clashes(var: &str, files: &[&Named], os: Os) -> Vec<Problem> {
    let mut alike: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for f in files {
        let key = match os.ignores_case() {
            true => f.name.to_lowercase(),
            false => f.name.to_string(),
        };
        alike.entry(key).or_default().push(f.name);
    }
    alike
        .into_values()
        .filter(|names| names.len() > 1)
        .map(|names| {
            let text = match names.iter().all(|n| *n == names[0]) {
                true => format!(
                    "{} files are called `{}`. Each needs a name of its own: rename all \
                     but one.",
                    names.len(),
                    cut(names[0])
                ),
                false => format!(
                    "`{}` differ only in upper and lower case, which the disk there takes \
                     for one name. Rename all but one.",
                    names
                        .iter()
                        .map(|n| cut(n))
                        .collect::<Vec<_>>()
                        .join("` and `")
                ),
            };
            Problem::of(var, text)
        })
        .collect()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
#[path = "peer_tests.rs"]
mod peer_tests;
#[cfg(test)]
#[path = "required_tests.rs"]
mod required_tests;
