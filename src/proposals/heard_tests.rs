use super::*;
use crate::model::{Direction, TransferRecord};
use crate::proposals::tests::sent;
use crate::proposals::{Item, Kind};
use uuid::Uuid;

/// 1.0.193 reads the reply and no reason of an item.
#[test]
fn an_older_version_hears_the_reasons_in_the_reply() {
    let item = |reason: &str| Item {
        options: Default::default(),
        project: Uuid::from_u128(9),
        note: String::new(),
        reason: String::new(),
        what: What::PullFiles,
        rejection_reason: reason.into(),
        state: State::Rejected,
        problem: None,
    };
    let of = |reply: &str, reasons: [&str; 2]| Received {
        id: Uuid::from_u128(1),
        from: Uuid::from_u128(2),
        from_name: "Laptop".into(),
        at_ms: 5,
        items: reasons.map(item).into(),
        reply: reply.into(),
        done_at_ms: Some(9),
    };
    for (reply, reasons, older) in [
        ("Ask me first.", ["", ""], "Ask me first."),
        ("", ["", "It pulls already."], "Item 2: It pulls already."),
        (
            "Thanks.",
            ["Not this one", "Nor this"],
            "Thanks. Item 1: Not this one Item 2: Nor this",
        ),
    ] {
        let heard = of(reply, reasons).heard(&[]);
        assert_eq!(heard.reply, older);
        let mut mine = sent(&[State::Waiting, State::Waiting]);
        mine.hear(&heard, 7, &[]);
        assert_eq!(mine.reply, reply);
        assert_eq!(mine.items[1].rejection_reason, reasons[1]);
    }
}

/// That computer may be changed to send the id of anything, and a program
/// would push what it stands for here.
#[test]
fn no_new_project_has_the_id_of_another_one_here() {
    let id = Uuid::from_u128;
    let project = |n: u128, name: &str| Project {
        id: id(n),
        name: name.into(),
        folders: Vec::new(),
        primary: id(n),
        commands: Vec::new(),
        last_transfer: None,
        description: Default::default(),
    };
    let here = [project(10, "secrets"), project(20, "garden")];
    for (says, told) in [(50, 50), (20, 20), (10, 0)] {
        let mut mine = sent(&[State::Waiting]);
        let item = &mut mine.items[0];
        (item.kind, item.name) = (Kind::CreateProject, "Garden".into());
        let mut heard = Heard {
            items: vec![State::Applied],
            reply: String::new(),
            own_reply: None,
            about: mine.items.clone(),
        };
        heard.about[0].project = id(says);
        assert!(mine.hear(&heard, 7, &here));
        assert_eq!(mine.items[0].project, id(told));
        // Pulled since and renamed here, it is still that one.
        mine.hear(&heard, 8, &[project(50, "fruit")]);
        assert_eq!(mine.items[0].project, id(told));
    }
}

/// Renamed there and pulled by that name before the program asked how it
/// went: the two exchanged it since, and no other computer did.
#[test]
fn a_new_project_that_was_pulled_before_it_is_heard_of_keeps_its_id() {
    let id = Uuid::from_u128;
    let mut heard = Heard {
        items: vec![State::Applied],
        reply: String::new(),
        own_reply: None,
        about: Vec::new(),
    };
    for (after, by, told) in [(1, 0, 50), (0, 0, 50), (-1, 0, 0), (1, 7, 0)] {
        let mut mine = sent(&[State::Waiting]);
        (mine.at_ms, mine.items[0].kind) = (1000, Kind::CreateProject);
        heard.about = mine.items.clone();
        heard.about[0].project = id(50);
        let here = Project {
            id: id(50),
            name: "fruit".into(),
            folders: Vec::new(),
            primary: id(50),
            commands: Vec::new(),
            last_transfer: Some(TransferRecord {
                at_ms: mine.at_ms + after,
                peer: id(mine.to.as_u128() + by),
                direction: Direction::Pull,
                files: 1,
                by_peer: false,
            }),
            description: Default::default(),
        };
        mine.hear(&heard, 2000, &[here]);
        assert_eq!(mine.items[0].project, id(told), "{after} {by}");
    }
}
