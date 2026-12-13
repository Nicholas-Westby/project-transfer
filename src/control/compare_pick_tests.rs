use super::*;
use crate::model::{Folder, Permissions, ProjectId};
use crate::protocol::ProjectSummary;
use serde_json::Value;

fn id(n: u128) -> uuid::Uuid {
    uuid::Uuid::from_u128(n)
}

fn project(n: u128, name: &str) -> Project {
    let folder = Folder {
        id: id(n + 1),
        name: "app".into(),
        local_path: None,
    };
    Project {
        id: id(n),
        name: name.into(),
        primary: folder.id,
        folders: vec![folder],
        commands: Vec::new(),
        last_transfer: None,
        description: Default::default(),
    }
}

fn summary(n: u128, name: &str) -> ProjectSummary {
    ProjectSummary {
        id: id(n),
        name: name.into(),
    }
}

const ALL: Permissions = Permissions {
    may_push_to_me: true,
    may_pull_from_me: true,
};

fn desk<'a>(
    allows: Permissions,
    projects: &'a [ProjectSummary],
    offers: &'a [ProjectId],
) -> Computer<'a> {
    Computer {
        id: id(1),
        name: "Desk",
        allows,
        projects,
        pull_offers: offers,
        push_offers: &[],
    }
}

/// The status and the error of a refusal.
fn said(reply: Reply) -> (u16, String) {
    let body: Value = serde_json::from_slice(&reply.body).unwrap();
    (reply.status, body["error"].as_str().unwrap().to_string())
}

fn refusal<T>(picked: Result<T, Reply>) -> (u16, String) {
    match picked {
        Ok(_) => panic!("picked"),
        Err(reply) => said(reply),
    }
}

#[test]
fn a_project_is_named_by_its_name_or_either_computers_id() {
    // Each computer made `garden`: a transfer would match them by name.
    let here = [project(10, "garden")];
    let there = [summary(20, "garden")];
    let c = desk(ALL, &there, &[]);
    for given in [
        "garden",
        " Garden ",
        &id(10).to_string(),
        &id(20).to_string(),
    ] {
        let picked = pick(given, &here, &c).unwrap_or_else(|_| panic!("{given}"));
        let p = picked.project;
        assert_eq!((p.id, p.there), (id(20), true), "{given}");
        assert_eq!(p.mine.map(|m| m.id), Some(id(10)), "{given}");
        assert_eq!((picked.push, picked.pull), (true, true));
    }
}

#[test]
fn a_name_none_or_several_have_is_said() {
    let here = [project(10, "notes"), project(30, "notes")];
    let there = [summary(20, "garden")];
    let c = desk(ALL, &there, &[]);
    let (status, why) = refusal(pick("pond", &here, &c));
    assert_eq!(status, 404);
    assert!(
        why.starts_with("Neither this computer nor Desk has a project `pond`."),
        "{why}"
    );
    let (status, why) = refusal(pick("notes", &here, &c));
    assert_eq!(status, 409);
    assert!(why.contains("Give the project's id instead"), "{why}");
}

#[test]
fn a_compare_goes_wherever_a_transfer_either_way_could() {
    let none = Permissions::default();
    let push = Permissions {
        may_push_to_me: true,
        may_pull_from_me: false,
    };
    // Only here: a push could send it.
    let here = [project(10, "notes")];
    let picked = pick("notes", &here, &desk(push, &[], &[])).ok().unwrap();
    assert_eq!((picked.push, picked.pull), (true, false));
    let (status, why) = refusal(pick("notes", &here, &desk(none, &[], &[])));
    assert_eq!(status, 403);
    let start = "Desk doesn't have `notes`, and doesn't let this computer push to it";
    assert!(why.starts_with(start), "{why}");

    // Only there: Pull files alone is enough.
    let there = [summary(20, "garden")];
    let offers = [id(20)];
    let picked = pick("garden", &[], &desk(none, &there, &offers))
        .ok()
        .unwrap();
    assert_eq!((picked.push, picked.pull), (false, true));
    let (status, why) = refusal(pick("garden", &[], &desk(push, &there, &[])));
    assert_eq!(status, 403);
    let start = "This computer doesn't have `garden`, and Desk doesn't let this computer pull it";
    assert!(why.starts_with(start), "{why}");

    // On both, neither way.
    let here = [project(20, "garden")];
    let (status, why) = refusal(pick("garden", &here, &desk(none, &there, &[])));
    assert_eq!(status, 403);
    assert!(
        why.starts_with("Desk lets this computer neither push `garden` to it nor pull it"),
        "{why}"
    );
}
