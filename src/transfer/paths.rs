//! Checks on paths that came from another computer, before any of them
//! touches the disk.

use std::io;
use std::path::{Path, PathBuf};

/// Checks a '/' separated path that came from another computer before it is
/// joined onto a folder. Returns a sentence saying what is wrong.
pub fn validate_rel(rel: &str) -> Result<(), String> {
    let bad = |why: &str| Err(format!("The path \"{rel}\" is not allowed: {why}."));
    if rel.is_empty() {
        return bad("it is empty");
    }
    if rel.contains('\0') {
        return bad("it contains a NUL character");
    }
    if rel.starts_with('/') || rel.starts_with('\\') {
        return bad("it is absolute");
    }
    let b = rel.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return bad("it starts with a letter and a colon, which Windows reads as a drive");
    }
    // Backslash separates on Windows, so it could hide a ".." or a link
    // from the checks below; such a name cannot exist there anyway.
    if rel.contains('\\') {
        return bad("it contains a backslash");
    }
    for part in rel.split('/') {
        match part {
            "" => return bad("it has an empty part"),
            "." | ".." => return bad("it has a \".\" or \"..\" part"),
            _ => {}
        }
        #[cfg(windows)]
        if crate::naming::windows_problem(part).is_some() {
            return bad("Windows cannot hold one of its names");
        }
    }
    Ok(())
}

/// Checks a project or folder name used as one path component.
pub fn validate_name(name: &str) -> Result<(), String> {
    validate_rel(name)?;
    if name.contains(['/', '\\']) {
        return Err(format!(
            "The name \"{name}\" is not allowed: it contains a slash."
        ));
    }
    Ok(())
}

pub(super) fn invalid(msg: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg)
}

/// Whether `part` has the form of the short name Windows makes for a long
/// one, `LONGFI~1.TXT` for `longfilename.txt`: eight characters at most
/// that end with `~` and a number, and an extension of three at most.
fn short_shaped(part: &str) -> bool {
    let (base, ext) = part.rsplit_once('.').unwrap_or((part, ""));
    let number = base.rsplit_once('~').map(|(_, n)| n);
    part.is_ascii()
        && base.len() <= 8
        && ext.len() <= 3
        && !base.contains('.')
        && number.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether `part` reaches something in `dir` that `dir` lists under
/// another name. A disk that keeps short names opens `GIT~1` for `.git`:
/// a file written by that name would replace one the other computer never
/// named, or land in a folder the ignore rules leave out. Only a name of
/// that form is looked up, so no other costs a listing.
fn reaches_another(dir: &Path, part: &str) -> io::Result<bool> {
    if !short_shaped(part) || std::fs::symlink_metadata(dir.join(part)).is_err() {
        return Ok(false);
    }
    for item in std::fs::read_dir(dir)? {
        let name = item?.file_name();
        if name.to_str().is_some_and(|n| n.eq_ignore_ascii_case(part)) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Joins a validated `rel` onto `root` component by component, refusing a
/// path that passes through a symbolic link, which could lead outside
/// `root`, and one that reaches a file or folder by another name than its
/// folder lists (`reaches_another`).
pub fn safe_join(root: &Path, rel: &str) -> io::Result<PathBuf> {
    validate_rel(rel).map_err(invalid)?;
    let parts: Vec<&str> = rel.split('/').collect();
    let mut path = root.to_path_buf();
    let mut checking = true;
    for (i, part) in parts.iter().enumerate() {
        // Nothing below a missing component is there to be reached.
        if checking && reaches_another(&path, part)? {
            return Err(invalid(format!(
                "The path \"{rel}\" is not allowed: `{part}` is a short name this disk keeps \
                 for another name in the same folder, which it would reach. Rename one of the \
                 two."
            )));
        }
        path.push(part);
        if !checking || i + 1 == parts.len() {
            continue;
        }
        match std::fs::symlink_metadata(&path) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(invalid(format!(
                    "The path \"{rel}\" is not allowed: it passes through a symbolic link."
                )));
            }
            Ok(_) => {}
            // Nothing below a missing component can be a link.
            Err(_) => checking = false,
        }
    }
    Ok(path)
}

#[cfg(test)]
#[path = "paths_tests.rs"]
mod tests;
