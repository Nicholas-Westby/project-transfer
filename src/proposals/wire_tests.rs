use super::*;
use crate::chain::testing::{chain, step};
use crate::proposals::{Layout, Layouts, ToldGroup, ToldRow};
use crate::protocol::{Request, Response};
use uuid::Uuid;

#[test]
fn a_proposal_reads_back_as_it_was_sent() {
    let items = vec![
        ProposedItem {
            options: Default::default(),
            project: Uuid::from_u128(1),
            note: String::new(),
            reason: "For releases.".into(),
            what: Proposed::New {
                label: "Tag release".into(),
                line: "git tag \"$INPUT_TAG\"".into(),
                description: String::new(),
                inputs: vec![("INPUT_TAG".into(), "line".into())],
            },
        },
        ProposedItem {
            options: Default::default(),
            project: Uuid::from_u128(1),
            note: String::new(),
            reason: "Shorter tokens.".into(),
            what: Proposed::Change {
                command: Uuid::from_u128(2),
                label: None,
                line: Some("./token.sh --ttl 15m".into()),
                description: None,
                inputs: vec![],
            },
        },
        ProposedItem {
            options: Default::default(),
            project: Uuid::from_u128(1),
            note: String::new(),
            reason: String::new(),
            what: Proposed::PullFiles,
        },
    ];
    let sent = Request::Propose {
        items,
        held: vec![],
    };
    let json = serde_json::to_string(&sent).unwrap();
    assert_eq!(serde_json::from_str::<Request>(&json).unwrap(), sent);
    assert_eq!(sent.kind(), "Propose");
    // As every version so far sent and reads it, but for a groups item.
    assert!(!json.contains("held"), "{json}");
    let old = r#"{"Propose":{"items":[]}}"#;
    let Request::Propose { held, .. } = serde_json::from_str(old).unwrap() else {
        panic!("not a proposal");
    };
    assert!(held.is_empty());
}

/// Beside the command's name, which stays what every version so far reads.
/// A chain without such a step is sent as it always was.
#[test]
fn a_step_says_its_project_beside_its_command() {
    let format = Named {
        project: Some("shared-tools".into()),
        ..Named::from("Format")
    };
    let steps = |second: Named| chain([step(Named::from("Build")), step(second)]);
    let json = |steps: &Chain<Named>| serde_json::to_string(steps).unwrap();
    let with = r#"{"groups":[{"command":"Build","when":"AllPassed"},{"command":"Format","project":"shared-tools","when":"AllPassed"}]}"#;
    let without = with.replace(r#""project":"shared-tools","#, "");
    for (steps, sent) in [
        (steps(format), with),
        (steps(Named::from("Format")), &without),
    ] {
        assert_eq!(json(&steps), sent);
        assert_eq!(serde_json::from_str::<Chain<Named>>(sent).unwrap(), steps);
    }
}

#[test]
fn what_is_left_out_of_a_change_reads_as_unchanged() {
    let json = r#"{"project":"00000000-0000-0000-0000-000000000001",
        "what":{"Change":{"command":"00000000-0000-0000-0000-000000000002","line":"make"}}}"#;
    let item: ProposedItem = serde_json::from_str(json).unwrap();
    let Proposed::Change {
        label,
        line,
        description,
        inputs,
        ..
    } = item.what
    else {
        panic!("{:?}", item.what)
    };
    assert_eq!(
        (label, line, description),
        (None, Some("make".into()), None)
    );
    assert!(inputs.is_empty() && item.note.is_empty());
}

#[test]
fn a_status_from_an_older_version_takes_no_proposals() {
    let old = r#"{"Status":{"allows":{"may_push_to_me":false,"may_pull_from_me":true},
        "projects":[],"remote_commands":[]}}"#;
    let Response::Status {
        proposals,
        command_groups,
        ..
    } = serde_json::from_str(old).unwrap()
    else {
        panic!("not a status");
    };
    assert!(!proposals && !command_groups);
}

#[test]
fn answers_read_back_as_they_were_sent() {
    let answers = [
        Answer::Taken {
            id: Uuid::from_u128(5),
        },
        Answer::Bad {
            reason: "1 item can't be proposed.".into(),
            problems: vec![ItemProblem {
                item: 0,
                problem: "The name is empty.".into(),
            }],
        },
        Answer::Later {
            reason: "Wait.".into(),
            retry_after_s: 30,
            waiting: Some(Uuid::from_u128(6)),
        },
        Answer::Off {
            reason: "Off.".into(),
        },
    ];
    for answer in answers {
        let sent = Response::Proposal(answer);
        let json = serde_json::to_string(&sent).unwrap();
        assert_eq!(serde_json::from_str::<Response>(&json).unwrap(), sent);
    }
    let heard = Response::ProposalState(Some(Heard {
        items: vec![
            State::Accepted {
                command: Uuid::from_u128(7),
            },
            State::Withdrawn,
            State::TurnedAway,
        ],
        reply: "Thanks.".into(),
        own_reply: None,
        about: vec![crate::proposals::SentItem {
            kind: crate::proposals::Kind::New,
            project: Uuid::from_u128(9),
            project_name: "Site".into(),
            name: "Lint".into(),
            command: None,
            rejection_reason: String::new(),
            state: State::Withdrawn,
        }],
    }));
    let json = serde_json::to_string(&heard).unwrap();
    assert_eq!(serde_json::from_str::<Response>(&json).unwrap(), heard);
    // What a proposal stands as reads without the names, as sent before
    // they were.
    let bare = r#"{"ProposalState":{"items":["Rejected"],"reply":""}}"#;
    let Response::ProposalState(Some(h)) = serde_json::from_str(bare).unwrap() else {
        panic!("{bare}")
    };
    assert!(h.about.is_empty());
}

/// They go back to a program, which names a group or a command by them.
#[test]
fn the_groups_another_computer_tells_have_plain_names() {
    let id = Uuid::from_u128(1);
    let row = |name: &str| ToldRow {
        id,
        name: name.into(),
    };
    let told = Layout {
        project: Uuid::from_u128(2),
        groups: vec![ToldGroup {
            name: "\u{202E}Release\u{200B}\n".into(),
            commands: vec![row("\u{202E}Deploy\u{A0}now\n")],
        }],
        ungrouped: vec![row("\u{200B}")],
        ignores: None,
    };
    let answer = Response::CommandGroups(Layouts::Of(vec![told])).made_plain(None);
    let Response::CommandGroups(Layouts::Of(told)) = answer else {
        panic!("not groups");
    };
    assert_eq!(told[0].groups[0].name, "Release");
    assert_eq!(told[0].groups[0].commands[0].name, "Deploy now");
    assert_eq!(told[0].ungrouped[0].name, crate::plain::command("", id));
}
