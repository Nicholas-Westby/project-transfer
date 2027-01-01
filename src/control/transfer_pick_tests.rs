use super::*;
use crate::model::{Folder, InstanceId};
use serde_json::Value;
use std::time::Duration;

fn id(n: u128) -> uuid::Uuid {
    uuid::Uuid::from_u128(n)
}

fn peer(n: u128, name: &str) -> Peer {
    Peer {
        id: id(n),
        name: name.into(),
        fingerprint: "ab".into(),
        allows: Permissions::default(),
        granted: Permissions::default(),
        last_address: None,
        via: None,
    }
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

fn ask(direction: Direction, project: &str) -> TransferBody {
    TransferBody {
        direction,
        project: project.into(),
        computer: None,
        timeout: Duration::from_secs(120),
        only: None,
        length: Default::default(),
    }
}

/// The status and the error of a refusal.
fn said(reply: Reply) -> (u16, String) {
    let body: Value = serde_json::from_slice(&reply.body).unwrap();
    (reply.status, body["error"].as_str().unwrap().to_string())
}

const BOTH: Permissions = Permissions {
    may_push_to_me: true,
    may_pull_from_me: true,
};

#[test]
fn the_computer_is_named_by_name_or_id_or_is_the_only_one() {
    let desk = peer(1, "Desktop");
    assert_eq!(
        computer(std::slice::from_ref(&desk), None).unwrap().id,
        id(1)
    );
    let both = [desk, peer(2, "Laptop")];
    assert_eq!(computer(&both, Some("laptop")).unwrap().id, id(2));
    let by_id = id(1).to_string();
    assert_eq!(computer(&both, Some(&by_id)).unwrap().id, id(1));
    let (status, why) = said(computer(&both, None).unwrap_err());
    assert_eq!(status, 400);
    assert!(why.contains("paired with Desktop, Laptop."), "{why}");
    let (status, why) = said(computer(&both, Some("Server")).unwrap_err());
    assert_eq!(status, 404);
    assert!(
        why.contains("named `Server`. It is paired with Desktop, Laptop."),
        "{why}"
    );
    let twins = [peer(1, "Desktop"), peer(2, "desktop")];
    assert_eq!(said(computer(&twins, Some("Desktop")).unwrap_err()).0, 409);
    let (status, why) = said(computer(&[], None).unwrap_err());
    assert_eq!(status, 404);
    assert!(why.contains("isn't paired with any computer"), "{why}");
}

#[test]
fn a_push_names_a_project_here_and_needs_the_other_computer_to_let_this_one_push() {
    let mut desk = peer(1, "Desktop");
    let here = [project(10, "garden"), project(20, "notes")];
    let none: [ProjectSummary; 0] = [];
    let there = |allows| There {
        allows,
        projects: &none,
        pull_offers: &[],
        push_offers: &[],
        made: &[],
    };
    let (status, why) = said(
        super::project(
            &ask(Direction::Push, "garden"),
            &desk,
            &here,
            &there(Permissions::default()),
        )
        .unwrap_err(),
    );
    assert_eq!(status, 403);
    assert!(
        why.starts_with("Desktop doesn't let this computer push to it, so nothing was pushed."),
        "{why}"
    );
    desk.allows = BOTH;
    let (job, req) =
        super::project(&ask(Direction::Push, "GARDEN"), &desk, &here, &there(BOTH)).unwrap();
    assert_eq!((job.project, job.project_name.as_str()), (id(10), "garden"));
    assert_eq!((job.computer, job.command), (InstanceId::from(id(1)), None));
    assert_eq!(
        (req.peer, req.project, req.direction, req.send_everything),
        (id(1), id(10), Direction::Push, false)
    );
    let by_id = ask(Direction::Push, &id(20).to_string());
    assert_eq!(
        super::project(&by_id, &desk, &here, &there(BOTH))
            .unwrap()
            .0
            .project_name,
        "notes"
    );
    let missing = ask(Direction::Push, "pond");
    let (status, why) = said(super::project(&missing, &desk, &here, &there(BOTH)).unwrap_err());
    assert_eq!(status, 404);
    assert_eq!(
        why,
        "There is no project `pond` on this computer. GET /v1/projects lists the ones there are."
    );
    let twins = [project(10, "garden"), project(20, "Garden")];
    let (status, _) = said(
        super::project(&ask(Direction::Push, "garden"), &desk, &twins, &there(BOTH)).unwrap_err(),
    );
    assert_eq!(status, 409);
}

#[test]
fn a_project_matched_by_name_answers_to_either_id_and_takes_the_other_computers() {
    let desk = Peer {
        allows: BOTH,
        ..peer(1, "Desktop")
    };
    let here = [project(10, "garden")];
    let theirs = [summary(50, "Garden")];
    let there = There {
        allows: BOTH,
        projects: &theirs,
        pull_offers: &[],
        push_offers: &[],
        made: &[],
    };
    for given in [id(10), id(50)] {
        let push = ask(Direction::Push, &given.to_string());
        let (job, req) = super::project(&push, &desk, &here, &there).unwrap();
        assert_eq!((job.project, req.project), (id(50), id(10)), "{given}");
        let pull = ask(Direction::Pull, &given.to_string());
        let (job, req) = super::project(&pull, &desk, &here, &there).unwrap();
        assert_eq!((job.project, req.project), (id(50), id(10)), "{given}");
        assert_eq!(job.project_name, "Garden");
    }
}

#[test]
fn a_pull_names_a_project_there_and_needs_pulling_or_pull_files_for_it() {
    let desk = peer(1, "Desktop");
    let theirs = [summary(50, "garden"), summary(60, "notes")];
    let offers = [id(60)];
    let there = There {
        allows: Permissions::default(),
        projects: &theirs,
        pull_offers: &offers,
        push_offers: &[],
        made: &[],
    };
    let (status, why) =
        said(super::project(&ask(Direction::Pull, "garden"), &desk, &[], &there).unwrap_err());
    assert_eq!(status, 403);
    assert!(
        why.starts_with(
            "Desktop doesn't let this computer pull `garden` from it, so nothing was pulled."
        ),
        "{why}"
    );
    assert!(why.ends_with("add Pull files to the project and tick this computer for it."));
    // New here: the pull asks for it by the other computer's id.
    let (job, req) = super::project(&ask(Direction::Pull, "notes"), &desk, &[], &there).unwrap();
    assert_eq!((job.project, req.project), (id(60), id(60)));
    assert_eq!(
        (job.direction, job.with()),
        (Direction::Pull, "from Desktop".into())
    );
    let open = There {
        allows: BOTH,
        ..there
    };
    assert!(super::project(&ask(Direction::Pull, "garden"), &desk, &[], &open).is_ok());
    let (status, why) =
        said(super::project(&ask(Direction::Pull, "pond"), &desk, &[], &open).unwrap_err());
    assert_eq!(status, 404);
    assert_eq!(
        why,
        "Desktop has no project `pond`. GET /v1/projects lists the ones there are."
    );
    // Only this computer has it: there is nothing to pull.
    let here = [project(10, "pond")];
    let pond = ask(Direction::Pull, "pond");
    assert_eq!(
        said(super::project(&pond, &desk, &here, &open).unwrap_err()).0,
        404
    );
}

/// A program was told the id of a project that the other computer added as it
/// proposed. That one can have another name by now, one that another project
/// here has. Once it is here too, it goes by its id, whatever it is called.
#[test]
fn the_id_of_a_proposed_project_moves_no_other_one() {
    let desk = peer(1, "Desktop");
    let here = [
        project(10, "secrets"),
        project(20, "garden"),
        project(60, "fruit"),
    ];
    for (made, name, fits) in [
        (50, "garden", Some(20)),
        (50, "secrets", None),
        (60, "fruit", Some(60)),
        (60, "garden", Some(60)),
        (60, "secrets", Some(60)),
    ] {
        let theirs = [summary(made, name)];
        let there = There {
            allows: BOTH,
            projects: &theirs,
            pull_offers: &[],
            push_offers: &[],
            made: &[(id(made), "Garden".into())],
        };
        for way in [Direction::Push, Direction::Pull] {
            let ask = ask(way, &id(made).to_string());
            let got = super::project(&ask, &desk, &here, &there);
            if let Some(fits) = fits {
                assert_eq!(got.unwrap().1.project, id(fits), "{way:?} {name}");
                continue;
            }
            let (status, why) = said(got.unwrap_err());
            assert_eq!(status, 409, "{way:?} {name}");
            let both = "as you proposed `Garden`. It now goes with `secrets` on this computer";
            assert!(why.contains(both), "{why}");
        }
    }
}
