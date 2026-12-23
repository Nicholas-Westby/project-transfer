//! Whether a file's own name can name its copy on the computer that runs
//! the command. The sender chose it, so it is held to the rules of the
//! system that keeps the copy, and to a few that keep a command safe.

use super::{FileInput, Named, Origin, Problem};
use crate::code_page::{Fit, Reading, parts, powershell_space};
use crate::input_types::BATCH;
use crate::model::Os;
use crate::naming::{self, NameProblem};

/// The most bytes a name takes on each of the systems the app runs on.
const MAX_NAME: usize = 255;

/// Why `name` can't name a file on a computer that runs `os`, as words
/// that follow the file in a sentence; None when it can.
pub fn name_problem(name: &str, os: Os) -> Option<String> {
    if name.is_empty() {
        return Some("has no name".into());
    }
    if name == "." || name == ".." {
        return Some("has a name that means a folder".into());
    }
    if name.contains('/') || (os == Os::Windows && name.contains('\\')) {
        return Some("has a slash in its name".into());
    }
    if name.len() > MAX_NAME {
        return Some(format!("has a name longer than {MAX_NAME} bytes"));
    }
    if name.chars().any(char::is_control) {
        return Some("has a control character in its name".into());
    }
    // As a path input can't: a command that lists the folder could take
    // the name for an option.
    if name.starts_with('-') {
        return Some(
            "has a name that starts with a dash, which a command could take for an option".into(),
        );
    }
    // Hidden, and some of those set up a program where they lie, such as a
    // `.git` file: a command that copies the folder into a project would
    // take them along unseen.
    if name.starts_with('.') {
        return Some("has a name that starts with a dot, as a hidden file's does".into());
    }
    if os != Os::Windows {
        return None;
    }
    Some(match naming::windows_problem(name)? {
        NameProblem::ReservedOnWindows => {
            "has a name Windows keeps for a device, and the command runs on Windows".into()
        }
        NameProblem::BadCharOnWindows(c) => format!(
            "has {c} in its name, which Windows doesn't allow, and the command runs on Windows"
        ),
        NameProblem::TrailingDotOrSpace => "has a name that ends with a dot or a space, which \
                                            Windows leaves off, and the command runs on Windows"
            .into(),
        NameProblem::CaseCollision(_) => return None,
    })
}

/// Why `name`, which another computer chose and can name a file's copy as
/// it is, can't be handed to a command on one that runs `os`, as words that
/// follow the file in a sentence. The copy's path ends in it, and Windows
/// runs a `.cmd` or `.bat` file through `cmd.exe`, which reads `BATCH` in
/// a path as in any other value (`input_types::from_afar`). Not asked of
/// the files its own user chooses: `Q&A.txt` is a usual name.
pub fn batch_problem(name: &str, os: Os) -> Option<String> {
    if os != Os::Windows {
        return None;
    }
    let read = name.chars().find(|c| BATCH.contains(c))?;
    Some(format!(
        "has {read} in its name, which a `.cmd` or `.bat` file would read as an instruction, \
         and the command runs on Windows"
    ))
}

/// Why `name`, which someone on the computer `origin` says chose, can't go
/// to a command on one that runs `os`, as words that follow the file in a
/// sentence.
pub(super) fn problem(name: &str, os: Os, origin: Origin) -> Option<String> {
    name_problem(name, os).or_else(|| match origin {
        Origin::Afar => batch_problem(name, os),
        Origin::Here => None,
    })
}

/// Why `name`, which has no `problem` as it is, has one for a program
/// that reads text in the code page of the computer that keeps the copy
/// (`crate::code_page`), as words that follow the file in a sentence.
/// Such a program gets the copy's path with each look-alike as the plain
/// character, so a name of full-width dots and backslashes is to it a
/// path out of the folder the copy is in. `there` names that computer.
pub fn reading_problem(
    name: &str,
    os: Os,
    origin: Origin,
    fit: Fit,
    there: &str,
) -> Option<String> {
    let reading = Reading::by(name, fit)?;
    // The copy's path is one argument only while PowerShell puts quotes
    // around it, which it does for white space it knows.
    let apart = reading
        .fits
        .iter()
        .any(|(from, to)| parts(*to) && !powershell_space(*from));
    let why = match apart {
        true => "has a name that would reach them in pieces".to_string(),
        false => problem(&reading.text, os, origin)?,
    };
    Some(format!(
        "{why}, as some programs on {there} get it: Windows hands them {}",
        reading.said()
    ))
}

/// The files whose names hold up as they are and not as such a program
/// gets them. Only the computer that keeps the copies can tell, by its
/// own code page, so this is its check alone.
pub(super) fn read_by_programs(
    inputs: &[FileInput],
    files: &[Named],
    os: Os,
    origin: Origin,
    fit: Fit,
    there: &str,
) -> Vec<Problem> {
    let fine =
        |f: &&Named| inputs.iter().any(|i| i.var == f.var) && problem(f.name, os, origin).is_none();
    let read = |f: &Named| {
        let why = reading_problem(f.name, os, origin, fit, there)?;
        let text = format!("{} {why}. Rename the file, then try again.", f.shown);
        Some(Problem::of(f.var, text))
    };
    files.iter().filter(fine).filter_map(read).collect()
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
