//! A path that stays inside the folder a command runs in. How it is
//! written is checked everywhere, and the same on every system, so a value
//! refused on one computer is refused on all. Where it leads on disk can
//! only be checked by the computer that runs the command.
//!
//! The check is made when the run starts. Something that changes the
//! folder at that very moment, a push from a paired computer included,
//! could still swap a folder for a link behind it.

use std::fs;
use std::path::{Component, Path};

/// Whether `value` names something inside the folder a command runs in.
/// With `folder`, a link on the way that leads out of it counts too.
pub(super) fn check(value: &str, folder: Option<&Path>) -> Result<(), String> {
    written(value)?;
    match folder {
        Some(folder) => on_disk(value, folder),
        None => Ok(()),
    }
}

/// What the text alone says. A backslash separates folders on Windows, so
/// it is read as a separator everywhere: a name with one in it is rare,
/// and still inside the folder when read this way.
fn written(value: &str) -> Result<(), String> {
    if value.contains('\0') {
        return Err("It has a character no path can hold.".into());
    }
    if value.starts_with(['/', '\\']) {
        return Err("It starts at the top of a disk.".into());
    }
    let b = value.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return Err("It starts with a drive letter.".into());
    }
    // A shell leaves it alone in a variable, but programs that open the
    // path may not.
    if value.starts_with('~') {
        return Err("It starts at a home folder.".into());
    }
    let mut parts = value.split(['/', '\\']);
    if parts.clone().any(|part| part == "..") {
        return Err("It steps out of a folder with \"..\".".into());
    }
    // Windows opens `out.` as `out`, which the walk below never saw: a
    // name it reads as another is refused on every system.
    if parts.any(|part| part != "." && part.ends_with(['.', ' '])) {
        return Err("A name in it ends with a dot or a space, which Windows leaves off.".into());
    }
    if value.starts_with('-') {
        return Err(
            "It starts with a dash, which a command could take for an option. Put ./ in \
             front of it."
                .into(),
        );
    }
    Ok(())
}

/// Follows the path from `folder` as far as it exists. A link may lead
/// anywhere inside the folder, also to another link. One that leads out is
/// refused, and so is one that leads to nothing: writing would follow it.
fn on_disk(value: &str, folder: &Path) -> Result<(), String> {
    let out = || "It passes through a link that leads out of the folder.".to_string();
    let root = fs::canonicalize(folder)
        .map_err(|_| "The folder it would be in could not be read.".to_string())?;
    let mut at = root.clone();
    for part in Path::new(value).components() {
        match part {
            Component::Normal(name) => at.push(name),
            Component::CurDir => continue,
            // `written` let none of these through on this system.
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return Err(out()),
        }
        match fs::symlink_metadata(&at) {
            Ok(meta) if meta.file_type().is_symlink() => match fs::canonicalize(&at) {
                Ok(real) if real.starts_with(&root) => at = real,
                Ok(_) => return Err(out()),
                Err(_) => {
                    return Err("It passes through a link to something that is not \
                                      there, so where it ends can't be told."
                        .into());
                }
            },
            Ok(_) => {}
            // Nothing is here, so nothing below it can be a link.
            Err(_) => return Ok(()),
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "path_tests.rs"]
mod tests;
