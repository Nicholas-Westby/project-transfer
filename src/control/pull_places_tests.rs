use super::*;
use crate::control::pull::tests::pull_files;
use crate::model::{Folder, Project};
use crate::protocol::RemoteFolder;
use uuid::Uuid;

fn theirs_folder(id: u128, name: &str) -> RemoteFolder {
    RemoteFolder {
        id: Uuid::from_u128(id),
        name: name.into(),
        path: Some(format!("/srv/{name}")),
        home_hint: None,
        shown: None,
    }
}

/// A program is told to look at the folders before it asks for a pull,
/// so the list has to say where they are: the ones the pull writes to,
/// which `transfer::places` works out as the pull does.
#[test]
fn the_list_says_where_a_pull_writes_on_this_computer() {
    let cmd = pull_files();
    let dev = Path::new("/home/sam/Dev");
    let list = [ProjectSummary {
        id: cmd.command.project,
        name: "Garden".into(),
    }];
    let info = RemoteProject {
        name: "Garden".into(),
        folders: vec![theirs_folder(20, "garden"), theirs_folder(21, "docs")],
        primary: Uuid::from_u128(20),
        description: Default::default(),
        last_with_you: false,
    };
    let said = || {
        Ok(Theirs {
            projects: &list,
            info: &info,
        })
    };
    let places = |all: &[Project]| {
        let here = Here {
            projects: all,
            projects_folder: dev,
        };
        let entry = with_places(json!({ "name": "Pull files" }), &cmd, &here, said());
        assert_eq!(entry["name"], "Pull files");
        assert_eq!(entry["projects_folder"], "/home/sam/Dev");
        assert!(entry.get("folders_unknown").is_none(), "{entry}");
        entry["folders"].clone()
    };
    let under = |rest: &[&str]| {
        let at = rest
            .iter()
            .fold(dev.to_path_buf(), |at, part| at.join(part));
        at.display().to_string()
    };
    // New to this computer: every folder goes under the Projects folder,
    // and the entry says which folder there.
    assert_eq!(
        places(&[]),
        json!([
            { "name": "garden", "path": under(&["Garden", "garden"]), "new": true },
            { "name": "docs", "path": under(&["Garden", "docs"]), "new": true },
        ])
    );
    // The project itself, whatever it is called here: the place it has
    // for a folder, and where one it has no place for would go.
    let here = Project {
        id: cmd.command.project,
        name: "Plot".into(),
        folders: vec![Folder {
            id: Uuid::from_u128(20),
            name: "beds".into(),
            local_path: Some("/home/sam/work/beds".into()),
        }],
        primary: Uuid::from_u128(20),
        commands: Vec::new(),
        last_transfer: None,
        description: Default::default(),
    };
    assert_eq!(
        places(&[here]),
        json!([
            { "name": "beds", "path": "/home/sam/work/beds" },
            { "name": "docs", "path": under(&["Plot", "docs"]), "new": true },
        ])
    );
}

/// A place that was only guessed could be another than the pull takes.
#[test]
fn an_entry_says_so_when_the_other_computer_did_not_say_what_a_pull_goes_by() {
    let cmd = pull_files();
    let here = Here {
        projects: &[],
        projects_folder: Path::new("/home/sam/Dev"),
    };
    let why = "Host no longer has the project.";
    let entry = with_places(json!({}), &cmd, &here, Err(why.into()));
    assert_eq!(
        entry,
        json!({ "folders_unknown": why, "projects_folder": "/home/sam/Dev" })
    );
}
