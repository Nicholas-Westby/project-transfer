//! Where a `Pull files` writes on this computer, for the list to say
//! before a program asks for the pull.

use super::commands::Offered;
use crate::model::Project;
use crate::protocol::{ProjectSummary, RemoteProject};
use crate::transfer::places::of_unseen_pull;
use serde_json::{Value, json};
use std::path::Path;

/// What this computer places a pull's folders by.
pub struct Here<'a> {
    pub projects: &'a [Project],
    /// Where a folder new to this computer goes.
    pub projects_folder: &'a Path,
}

/// What the computer that keeps a `Pull files` said just now, which a
/// pull goes by: its projects, by which the pull is matched with one
/// here, and the project the command pulls, with its folders.
pub struct Theirs<'a> {
    pub projects: &'a [ProjectSummary],
    pub info: &'a RemoteProject,
}

/// Adds to the list's entry for `cmd`, a `Pull files`, where its pull
/// writes on this computer, so that a program can look there before it
/// asks: every folder the pull would write to, worked out the way the
/// pull does (`transfer::places`), and the Projects folder, where a
/// folder new to this computer goes. When the other computer didn't say
/// what a pull goes by, `theirs` is why, and the entry says that rather
/// than name a place that may not be the one.
pub fn with_places(
    mut entry: Value,
    cmd: &Offered,
    here: &Here,
    theirs: Result<Theirs, String>,
) -> Value {
    let (project, name) = (cmd.command.project, &cmd.computer_name);
    let under = here.projects_folder;
    let places = theirs
        .and_then(|t| of_unseen_pull(here.projects, under, t.projects, project, t.info, name));
    match places {
        Ok(folders) => {
            let one = |f: &crate::transfer::places::WritesTo| {
                let mut one = json!({ "name": f.name, "path": f.path.display().to_string() });
                if f.new {
                    one["new"] = json!(true);
                }
                one
            };
            entry["folders"] = folders.iter().map(one).collect();
        }
        Err(why) => entry["folders_unknown"] = json!(why),
    }
    entry["projects_folder"] = json!(under.display().to_string());
    entry
}

#[cfg(test)]
#[path = "pull_places_tests.rs"]
mod tests;
