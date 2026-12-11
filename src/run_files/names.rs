//! Whether a file's own name can name its copy on the computer that runs
//! the command. The sender chose it, so it is held to the rules of the
//! system that keeps the copy, and to a few that keep a command safe.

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
