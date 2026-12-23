//! The asking side: the files named for a run, looked at before anything
//! is sent, so that whoever named them hears of every problem at once.

use super::{FileInput, Named, Origin, Problem, rules, too_many};
use crate::input_types::Files;
use crate::model::Os;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// A file ready to send, as it was when looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local {
    pub var: String,
    pub path: PathBuf,
    /// Its own name, which its copy keeps.
    pub name: String,
    pub size: u64,
}

/// Looks at the files named for each of `inputs`, by their full paths on
/// this computer, for a run on a computer that runs `os`, to which they
/// are of `origin`. Inputs left out of `chosen` have none.
pub fn gather(
    inputs: &[FileInput],
    chosen: &[(String, Vec<PathBuf>)],
    os: Os,
    origin: Origin,
) -> Result<Vec<Local>, Vec<Problem>> {
    let count: usize = chosen.iter().map(|(_, paths)| paths.len()).sum();
    if let Some(p) = too_many(count) {
        return Err(vec![p]);
    }
    let mut found = Vec::new();
    let mut locals = Vec::new();
    for (var, paths) in chosen {
        // For one that takes a file, how many were given says it all.
        let takes_one = inputs
            .iter()
            .any(|i| i.var == *var && i.takes == Files::One);
        for (n, path) in paths.iter().enumerate() {
            // Said once, at its second time.
            let before = match takes_one {
                true => 0,
                false => paths[..n].iter().filter(|p| *p == path).count(),
            };
            if before == 1 {
                found.push(Problem::of(
                    var,
                    format!(
                        "{} is given more than once. Give each file once.",
                        quoted(path)
                    ),
                ));
            }
            if before > 0 {
                continue;
            }
            match look(path) {
                Ok((name, size)) => locals.push(Local {
                    var: var.clone(),
                    path: path.clone(),
                    name,
                    size,
                }),
                Err(why) => found.push(Problem::of(var, why)),
            }
        }
    }
    let named: Vec<Named> = locals
        .iter()
        .map(|l| Named {
            var: &l.var,
            name: &l.name,
            size: l.size,
            shown: quoted(&l.path),
        })
        .collect();
    // One that couldn't be looked at was still given.
    let given = |var: &str| {
        let paths = chosen.iter().filter(|(v, _)| v == var);
        paths.map(|(_, p)| p.len()).sum()
    };
    found.extend(rules(inputs, &named, given, os, origin));
    match found.is_empty() {
        true => Ok(locals),
        false => Err(found),
    }
}

/// The file's name and size, or why it can't be sent.
fn look(path: &Path) -> Result<(String, u64), String> {
    let shown = quoted(path);
    if !path.is_absolute() {
        return Err(format!(
            "{shown} isn't a full path on this computer. Give it from the top of the disk."
        ));
    }
    let meta = fs::metadata(path).map_err(|e| match e.kind() {
        ErrorKind::NotFound => format!("There is no file at {shown}."),
        ErrorKind::PermissionDenied => format!("{shown} can't be read: permission denied."),
        _ => format!("{shown} can't be read: {e}."),
    })?;
    if meta.is_dir() {
        return Err(format!(
            "{shown} is a folder. Give the full path of each file in it instead."
        ));
    }
    if !meta.is_file() {
        return Err(format!("{shown} isn't a file."));
    }
    // Not opened: a file in a cloud folder downloads whole when it is, and
    // the window looks as each file is chosen. One that can't be read is
    // found when it is copied or sent, still before the command starts.
    let name = path.file_name().and_then(|n| n.to_str());
    let name =
        name.ok_or_else(|| format!("The name of {shown} isn't text another computer reads."))?;
    Ok((name.to_string(), meta.len()))
}

/// Whether a file read between `before` and `after` stayed as it was: one
/// written in place keeps its size, but not the time it was changed.
pub fn unchanged(before: &fs::Metadata, after: &fs::Metadata) -> bool {
    before.len() == after.len() && before.modified().ok() == after.modified().ok()
}

fn quoted(path: &Path) -> String {
    format!("`{}`", path.display())
}
