use super::*;
use crate::model::{Command, Os};
use crate::remote_commands::{allow, pull_files};
use std::path::PathBuf;
use uuid::Uuid;

const SANDBOX: Uuid = Uuid::from_u128(7);

fn folder(n: u128, name: &str, placed: bool) -> Folder {
    Folder {
        id: Uuid::from_u128(n),
        name: name.into(),
        local_path: placed.then(|| PathBuf::from("/srv").join(name)),
    }
}

fn garden(folders: Vec<Folder>, commands: Vec<Command>) -> Project {
    Project {
        id: Uuid::from_u128(1),
        name: "garden".into(),
        primary: folders[0].id,
        folders,
        commands,
        last_transfer: None,
        description: Default::default(),
    }
}

/// A command this computer runs for the sandbox.
fn token() -> Command {
    let mut c = Command {
        id: Uuid::from_u128(50),
        label: "Token".into(),
        line: "gh auth token".into(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::current(),
        updated_at_ms: 1,
        deleted: false,
        chain: None,
        confirm: false,
        minimum_s: None,
        last_run_hash: None,
        linked_to: None,
        remote: None,
    };
    allow(&mut c, &[SANDBOX], 2);
    c
}

fn pulled() -> Vec<Command> {
    vec![pull_files(&[SANDBOX], 2)]
}

#[test]
fn no_folder_of_a_project_others_pull_is_moved_by_another_computer() {
    let p = garden(
        vec![folder(10, "app", true), folder(11, "data", true)],
        pulled(),
    );
    for f in &p.folders {
        assert_eq!(
            kept_in_place(&[], &p, f, "Desk").unwrap(),
            "Desk lets other computers pull the files of `garden`, so only its user can move \
             its folders. Change it on Desk."
        );
    }
    // With nobody ticked any more, folders move as before.
    let mut free = p.clone();
    allow(&mut free.commands[0], &[], 3);
    assert_eq!(kept_in_place(&[], &free, &free.folders[0], "Desk"), None);
}

#[test]
fn only_the_folder_commands_run_in_stays_for_a_project_that_runs_them_for_others() {
    let p = garden(
        vec![folder(10, "app", true), folder(11, "data", true)],
        vec![token()],
    );
    assert!(
        kept_in_place(&[], &p, &p.folders[0], "Desk")
            .unwrap()
            .contains("runs commands of `garden` for other computers in `app`")
    );
    assert_eq!(kept_in_place(&[], &p, &p.folders[1], "Desk"), None);
    let plain = garden(vec![folder(10, "app", true)], Vec::new());
    assert_eq!(kept_in_place(&[], &plain, &plain.folders[0], "Desk"), None);
}

#[test]
fn another_computer_adds_no_folder_to_a_project_others_pull() {
    let here = garden(vec![folder(10, "app", true)], pulled());
    let all = [here.clone()];
    // As it is, a push changes nothing about its folders.
    assert_eq!(placed_here_only(&all, &here, "Desk"), None);
    let mut more = here.clone();
    more.folders.push(folder(12, "secrets", false));
    assert_eq!(
        placed_here_only(&all, &more, "Desk").unwrap(),
        "Desk lets other computers pull the files of `garden`, so only its user can add a \
         folder to it or choose where one is. Do that on Desk, then try again."
    );
}

#[test]
fn nor_does_it_place_a_folder_that_has_no_place_yet() {
    // Taking the project in gives every such folder a place, whichever
    // folder the push is about.
    let here = garden(
        vec![folder(10, "app", true), folder(11, "data", false)],
        pulled(),
    );
    assert!(placed_here_only(std::slice::from_ref(&here), &here, "Desk").is_some());
}

#[test]
fn a_folder_commands_run_in_is_not_placed_by_another_computer_either() {
    let here = garden(
        vec![folder(10, "app", false), folder(11, "data", true)],
        vec![token()],
    );
    assert!(
        placed_here_only(std::slice::from_ref(&here), &here, "Desk")
            .unwrap()
            .contains("which has no place there yet")
    );
    // Its other folders are placed as before.
    let other = garden(
        vec![folder(10, "app", true), folder(11, "data", false)],
        vec![token()],
    );
    assert_eq!(
        placed_here_only(std::slice::from_ref(&other), &other, "Desk"),
        None
    );
}

#[test]
fn a_project_new_here_and_one_nobody_goes_by_are_taken_in_as_before() {
    let incoming = garden(vec![folder(10, "app", false)], Vec::new());
    assert_eq!(placed_here_only(&[], &incoming, "Desk"), None);
    let here = garden(vec![folder(10, "app", false)], Vec::new());
    let mut more = here.clone();
    more.folders.push(folder(12, "extra", false));
    assert_eq!(placed_here_only(&[here], &more, "Desk"), None);
}
