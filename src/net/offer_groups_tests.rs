//! What a paired computer hears of the command groups here: nothing that
//! tells a project it doesn't have from one that isn't here, and nothing
//! of any once proposals are off or it isn't paired.

use super::*;
use crate::model::TakeProposals;
use crate::net::gate::UNPAIRED;
use crate::proposals::{Between, Held, Layouts};

const NOWHERE: Uuid = Uuid::from_u128(99);

/// Sandbox asks for the groups of `project`, as it would with these
/// `folders` in its own copy.
fn groups_of(d: &Desk, project: Uuid, folders: &[Uuid]) -> Request {
    let between = Between {
        asker: "ff",
        asked: &d.s.identity.fingerprint(),
    };
    asks(project, folders, between)
}

fn asks(id: Uuid, folders: &[Uuid], between: Between) -> Request {
    let folder = |id: &Uuid| Folder {
        id: *id,
        name: String::new(),
        local_path: None,
    };
    let mut its = project(id, "", vec![folder(&NOWHERE)]);
    its.folders = folders.iter().map(folder).collect();
    Request::CommandGroups {
        projects: vec![Held::show(&its, between)],
    }
}

/// Its id comes with every `Status`, its folders' only with the project or
/// a right to push or pull it.
#[tokio::test]
async fn a_project_that_only_this_computer_has_reads_as_one_that_is_not_here() {
    let mut d = desk(Permissions::default()).await;
    let garden = groups_of(&d, GARDEN, &[APP]);
    let answer = d.ask(garden).await;
    let Response::CommandGroups(Layouts::Of(told)) = answer else {
        panic!("{answer:?}");
    };
    assert_eq!((told.len(), told[0].project), (1, GARDEN));
    let nowhere = groups_of(&d, NOWHERE, &[APP]);
    let nothing = d.ask(nowhere).await;
    assert_eq!(nothing, Response::CommandGroups(Layouts::Of(vec![])));
    for folders in [&[][..], &[APP], &[NOWHERE]] {
        let tides = groups_of(&d, TIDES, folders);
        assert_eq!(d.ask(tides).await, nothing, "{folders:?}");
    }
}

/// A computer hears signs of the projects it lists when a program here asks
/// for its groups, whether it has them or not.
#[tokio::test]
async fn a_sign_this_computer_sent_shows_it_nothing_when_it_comes_back() {
    let mut d = desk(Permissions::default()).await;
    let me = d.s.identity.fingerprint();
    let sent = Between {
        asker: &me,
        asked: "ff",
    };
    let answer = d.ask(asks(TIDES, &[SRC], sent)).await;
    assert_eq!(answer, Response::CommandGroups(Layouts::Of(vec![])));
    // One of its own passes: it is the direction that tells them apart.
    let own = groups_of(&d, TIDES, &[SRC]);
    let Response::CommandGroups(Layouts::Of(told)) = d.ask(own).await else {
        panic!("not groups")
    };
    assert_eq!(told[0].project, TIDES);
}

#[tokio::test]
async fn turning_proposals_off_or_unpairing_ends_it_on_an_open_connection() {
    let mut d = desk(Permissions::default()).await;
    let both = [
        groups_of(&d, GARDEN, &[APP]),
        groups_of(&d, NOWHERE, &[APP]),
    ];
    d.s.settings.write().await.proposals = TakeProposals::Off;
    let mut heard = vec![];
    for req in both.clone() {
        let answer = d.ask(req).await;
        let Response::CommandGroups(Layouts::Off { reason }) = answer else {
            panic!("{answer:?}");
        };
        assert!(reason.contains("Desk's user doesn't take"), "{reason}");
        heard.push(reason);
    }
    assert_eq!(heard[0], heard[1]);
    d.s.settings.write().await.proposals = TakeProposals::On;
    d.s.peers.write().await.clear();
    for req in both {
        assert_eq!(d.refused(req).await, UNPAIRED);
    }
}
