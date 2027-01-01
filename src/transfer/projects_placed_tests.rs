//! Folders taken in from another computer that wait for this computer's
//! user to place them.

use super::tests::{folder, project};
use super::*;
use crate::model::Command;
use uuid::Uuid;

/// A project whose files `who` may pull, with one folder set up.
fn pulled(who: Uuid) -> Project {
    let mut p = project(vec![folder("app", Some("/dev/app"))]);
    p.commands = vec![crate::remote_commands::pull_files(&[who], 10)];
    p
}

#[test]
fn a_folder_of_a_project_others_pull_gets_no_place_from_another_computer() {
    let here = pulled(Uuid::new_v4());
    let mut incoming = here.clone();
    incoming.folders.push(folder("private", None));
    let added = incoming.folders[1].id;
    // Where the other computer keeps it, which could be anywhere here.
    let hints = HashMap::from([(added, PathBuf::from("/u/.ssh"))]);
    let mut all = vec![here.clone()];
    adopt(
        &mut all,
        &incoming,
        Path::new("/dev"),
        &HashMap::new(),
        Some(&hints),
    )
    .unwrap();
    // The folder is the project's now, for its user to place.
    assert_eq!(all[0].folders.len(), 2);
    assert_eq!(all[0].folders[1].local_path, None);
    assert_eq!(all[0].folders[0].local_path, Some("/dev/app".into()));
    // Nor is a place a preview worked out used: it went by that hint.
    let chosen = HashMap::from([(added, PathBuf::from("/u/.ssh"))]);
    let mut all = vec![here];
    let why = adopt(
        &mut all,
        &incoming,
        Path::new("/dev"),
        &chosen,
        Some(&hints),
    )
    .unwrap_err();
    assert!(why.contains("only you choose where"), "{why}");
    assert_eq!(all[0].folders.len(), 1, "nothing is taken in");

    // With nobody ticked, nothing reads the folders, and it is placed.
    let mut quiet = pulled(Uuid::new_v4());
    crate::remote_commands::allow(&mut quiet.commands[0], &[], 20);
    let mut incoming = quiet.clone();
    incoming.folders.push(folder("docs", None));
    let mut all = vec![quiet];
    let none = HashMap::new();
    adopt(&mut all, &incoming, Path::new("/dev"), &none, Some(&none)).unwrap();
    assert_eq!(
        all[0].folders[1].local_path,
        Some("/dev/Garden/docs".into())
    );
}

#[test]
fn the_folder_others_run_commands_in_gets_no_place_from_another_computer() {
    // The primary folder has no place yet; `docs` is added besides.
    let mut here = project(vec![folder("app", None)]);
    let mut token = Command {
        id: Uuid::new_v4(),
        label: "Token".into(),
        line: "gh auth token".into(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: crate::model::Os::current(),
        updated_at_ms: 1,
        deleted: false,
        chain: None,
        confirm: false,
        minimum_s: None,
        last_run_hash: None,
        linked_to: None,
        remote: None,
    };
    crate::remote_commands::allow(&mut token, &[Uuid::new_v4()], 2);
    here.commands = vec![token];
    let mut incoming = here.clone();
    incoming.folders.push(folder("docs", None));
    let hints = HashMap::from([(here.primary, PathBuf::from("/u/.ssh"))]);
    let mut all = vec![here];
    adopt(
        &mut all,
        &incoming,
        Path::new("/dev"),
        &HashMap::new(),
        Some(&hints),
    )
    .unwrap();
    assert_eq!(all[0].folders[0].local_path, None);
    // Nothing runs in its other folders, which are placed as ever.
    assert_eq!(
        all[0].folders[1].local_path,
        Some("/dev/Garden/docs".into())
    );
}

/// Nobody looked the transfer over, and it left a folder out: nothing the
/// other computer says of that folder gives it a place here.
#[test]
fn a_folder_an_unseen_transfer_left_out_waits_without_a_place() {
    let here = project(vec![folder("app", Some("/dev/app"))]);
    let mut incoming = here.clone();
    incoming.folders.push(folder("agents", None));
    incoming.folders.push(folder("docs", None));
    let (agents, docs) = (incoming.folders[1].id, incoming.folders[2].id);
    // The transfer covered `docs`, and chose where it goes.
    let chosen = HashMap::from([(docs, PathBuf::from("/dev/Garden/docs"))]);
    let mut all = vec![here];
    adopt(&mut all, &incoming, Path::new("/dev"), &chosen, None).unwrap();
    let placed = |id| {
        let found = all[0].folders.iter().find(|f| f.id == id);
        found.unwrap().local_path.clone()
    };
    assert_eq!(placed(docs), Some("/dev/Garden/docs".into()));
    assert_eq!(placed(agents), None);
}
