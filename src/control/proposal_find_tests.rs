use super::*;
use crate::control::proposal_body::ProposalBody;
use crate::model::{Os, Permissions};
use crate::proposals::Proposed;
use serde_json::{Value, json};

fn peer(n: u128, name: &str) -> Peer {
    Peer {
        id: Uuid::from_u128(n),
        name: name.into(),
        fingerprint: "ff".into(),
        allows: Permissions::default(),
        granted: Permissions::default(),
        last_address: None,
        via: None,
    }
}

fn error(r: Reply) -> (u16, String) {
    let body: Value = serde_json::from_slice(&r.body).unwrap();
    (r.status, body["error"].as_str().unwrap().to_string())
}

#[test]
fn the_computer_is_named_or_the_only_one() {
    let one = [peer(1, "Desktop")];
    assert_eq!(computer(&one, None).unwrap().name, "Desktop");
    let two = [peer(1, "Desktop"), peer(2, "Laptop")];
    assert_eq!(
        computer(&two, Some("laptop")).unwrap().id,
        Uuid::from_u128(2)
    );
    let id = Uuid::from_u128(1).to_string();
    assert_eq!(computer(&two, Some(&id)).unwrap().name, "Desktop");
    let (status, said) = error(computer(&two, None).unwrap_err());
    assert_eq!(status, 400);
    assert!(
        said.contains("`Desktop` (00000000-0000-0000-0000-000000000001)"),
        "{said}"
    );
    assert_eq!(error(computer(&two, Some("Studio")).unwrap_err()).0, 404);
    let twins = [peer(1, "Desktop"), peer(2, "desktop")];
    assert_eq!(error(computer(&twins, Some("Desktop")).unwrap_err()).0, 409);
    assert_eq!(error(computer(&[], None).unwrap_err()).0, 404);
}

fn offered(n: u128, label: &str, project: u128, builtin: Option<&str>) -> RemoteCommand {
    RemoteCommand {
        gated: false,
        project: Uuid::from_u128(project),
        project_name: "garden-planner".into(),
        id: Uuid::from_u128(n),
        label: label.into(),
        line: "./token.sh".into(),
        description: String::new(),
        input_types: Vec::new(),
        os: Os::MacOs,
        builtin: builtin.map(String::from),
        app: None,
        chain: None,
    }
}

type Found = Result<Vec<(ProposedItem, SentItem)>, Vec<ItemProblem>>;

fn there_find(items: Value) -> Found {
    find_with(items, Some(vec![]))
}

fn find_with(items: Value, both: Option<Vec<Held>>) -> Found {
    find_there(items, both, true)
}

fn find_there(items: Value, both: Option<Vec<Held>>, options: bool) -> Found {
    let body = ProposalBody::read(&serde_json::to_vec(&json!({ "items": items })).unwrap());
    let body = body.unwrap_or_else(|r| panic!("{}", String::from_utf8_lossy(&r.body)));
    let projects = [
        ProjectSummary {
            id: Uuid::from_u128(10),
            name: "garden-planner".into(),
        },
        ProjectSummary {
            id: Uuid::from_u128(11),
            name: "Site".into(),
        },
    ];
    let mut release = offered(23, "Release", 11, None);
    release.chain = Some(crate::chain::Outline {
        stamp: "ff".into(),
        chain: crate::chain::Chain::default(),
    });
    let offered = [
        offered(20, "API token", 10, None),
        offered(21, "Pull files", 10, Some("pull_files")),
        offered(22, "Deploy", 11, None),
        release,
    ];
    let there = There {
        name: "Desktop",
        projects: &projects,
        offered: &offered,
        both: both.as_deref(),
        options,
        reasons: options,
        project_edits: options,
    };
    find(&body.items, &there)
}

/// The other computer would turn it away in words that don't say what to
/// do about it here.
#[test]
fn a_move_it_would_turn_away_says_what_to_do_first() {
    let moved = |command: &str, both: Option<Vec<Held>>| {
        let items = json!([
            {"project": "garden-planner", "name": "Tag release", "command": "git tag v1"},
            {"project": "garden-planner", "change": "API token", "name": "Short token",
             "reason": "It is short."},
            {"project": "Site", "name": "Publish", "command": "./publish.sh"},
            {"project": "garden-planner", "reason": "Tidy up.", "groups": [
                {"action": "move", "command": "Tag release", "group": "Release"},
                {"action": "move", "command": command, "group": "Release"},
                {"action": "move", "command": "API token", "group": "Release"}
            ]}
        ]);
        let found = find_with(items, both);
        found.map(|_| ()).map_err(|problems| {
            assert_eq!((problems.len(), problems[0].item), (1, 3));
            problems[0].problem.clone()
        })
    };
    let has = |project: u128| {
        Some(vec![Held {
            project: Uuid::from_u128(project),
            folders: vec![],
        }])
    };
    let offered = Uuid::from_u128(20).to_string();
    let known = [
        "api token",
        "Tag release",
        "Short token",
        "Pull files",
        &offered,
    ];
    for both in [None, has(11), has(10)] {
        for command in known {
            assert_eq!(moved(command, both.clone()), Ok(()), "{command}");
        }
    }
    // Any other one is for that computer to find, where it looks for it.
    assert_eq!(moved("Lint", has(10)), Ok(()));
    let old = moved("Lint", None).unwrap_err();
    assert!(old.contains("Update Project Transfer on Desktop"), "{old}");
    // One added to another project, too.
    for command in ["Lint", "Publish"] {
        let not_here = moved(command, has(11)).unwrap_err();
        assert!(
            not_here.contains("doesn't have `garden-planner`") && not_here.contains(command),
            "{not_here}"
        );
    }
}

#[test]
fn each_item_finds_its_project_and_the_command_it_changes() {
    let found = there_find(json!([
        {"project": "Garden-Planner", "name": "Tag release", "command": "git tag v1"},
        {"project": "garden-planner", "change": "api token", "command": "./token.sh --ttl 15m",
         "reason": "Shorter tokens."},
        {"project": "00000000-0000-0000-0000-00000000000b", "pull_files": true}
    ]))
    .unwrap();
    let (wire, kept) = &found[1];
    assert_eq!(wire.project, Uuid::from_u128(10));
    let Proposed::Change { command, line, .. } = &wire.what else {
        panic!("{:?}", wire.what)
    };
    assert_eq!(
        (*command, line.as_deref()),
        (Uuid::from_u128(20), Some("./token.sh --ttl 15m"))
    );
    assert_eq!((kept.kind, kept.name.as_str()), (Kind::Change, "API token"));
    assert_eq!(kept.command, Some(Uuid::from_u128(20)));
    assert_eq!(found[0].1.name, "Tag release");
    assert_eq!(found[0].1.project_name, "garden-planner");
    assert_eq!(
        (found[2].1.kind, found[2].1.project_name.as_str()),
        (Kind::PullFiles, "Site")
    );
}

#[test]
fn what_isnt_there_is_said_for_each_item() {
    let problems = there_find(json!([
        {"project": "Garden", "name": "Tag", "command": "git tag v1"},
        {"project": "garden-planner", "change": "Pull files", "command": "x", "reason": "n"},
        {"project": "Site", "change": "Lint", "command": "x", "reason": "n"}
    ]))
    .unwrap_err();
    let said: Vec<&str> = problems.iter().map(|p| p.problem.as_str()).collect();
    assert_eq!(
        said[0],
        "Desktop has no project named `Garden`. Its projects: `garden-planner`, `Site`."
    );
    assert!(
        said[1].contains("It runs `API token` there for this computer."),
        "{}",
        said[1]
    );
    assert!(
        said[2].contains("doesn't run a command named `Lint` in `Site`"),
        "{}",
        said[2]
    );
    let items =
        ProposalBody::read(br#"{"items": [{"project": "x", "name": "Tag", "command": "c"}]}"#)
            .unwrap()
            .items;
    let reply = problems_reply("Nothing was proposed:", &problems[..1], &items);
    let (status, said) = error(reply);
    assert_eq!(status, 400);
    assert!(said.starts_with("Nothing was proposed: items[0] (`Tag`): Desktop has no project"));
}

/// An older version would drop the options and save the command without
/// them, and couldn't read an item with ignore rules at all.
#[test]
fn an_older_computer_is_sent_nothing_it_would_drop() {
    let new = |more: Value| {
        let mut item = json!({"project": "garden-planner", "name": "Tag", "command": "git tag v1"});
        item.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        item
    };
    let told = |item: Value| {
        let found = find_there(json!([item]), Some(vec![]), false);
        found.map(|_| ()).map_err(|mut p| p.remove(0).problem)
    };
    assert_eq!(told(new(json!({}))), Ok(()));
    for option in [
        json!({"require_approval": true}),
        json!({"rate_limit_seconds": 60}),
        json!({"hide_script": true}),
        json!({"run_directly": false}),
        json!({"group": "Release"}),
    ] {
        let why = told(new(option.clone())).unwrap_err();
        let name = option.as_object().unwrap().keys().next().unwrap();
        let about = format!("\"{name}\"");
        assert!(
            why.starts_with("The version of Project Transfer on Desktop takes none of")
                && why.contains(&about)
                && why.ends_with("Ask its user to update it, or leave that out."),
            "{why}"
        );
    }
    let rules = json!({"project": "garden-planner", "reason": "Build output.",
                       "ignores": {"add": ["coverage/"]}});
    let why = told(rules).unwrap_err();
    assert!(why.contains("takes no proposed ignore rules"), "{why}");
}

/// It would refuse a change without a note, and says nothing of a reason.
#[test]
fn an_older_computer_gets_the_reason_as_its_note() {
    let change = |reason: &str| {
        json!([{"project": "garden-planner", "change": "API token", "name": "Token",
                "reason": reason}])
    };
    let why = "Tokens last 15 minutes now.";
    let words = |options: bool| {
        let found = find_there(change(why), Some(vec![]), options).unwrap();
        let sent = found[0].0.clone();
        (sent.reason, sent.note)
    };
    assert_eq!(words(true), (why.to_string(), String::new()));
    assert_eq!(words(false), (String::new(), why.to_string()));
    let long = change(&"x".repeat(MAX_NOTE_CHARS + 1));
    assert!(find_there(long.clone(), Some(vec![]), true).is_ok());
    let refused = find_there(long, Some(vec![]), false).unwrap_err();
    assert!(refused[0].problem.contains("a reason of at most 120"));
}

/// Whether a change is to a command or to a chain shows once it is found,
/// also when it gives only a new name.
#[test]
fn a_change_is_to_a_chain_where_that_is_what_it_names() {
    let found = there_find(json!([
        {"project": "Site", "change": "Release", "chain": [{"run": "Deploy"}], "reason": "n"},
        {"project": "Site", "change": "Release", "name": "Ship", "reason": "n"},
        {"project": "Site", "change": "Deploy", "name": "Ship it", "reason": "n"},
        {"project": "Site", "name": "Nightly", "chain": [{"run": "Deploy"}]}
    ]))
    .unwrap();
    let kinds: Vec<Kind> = found.iter().map(|(_, kept)| kept.kind).collect();
    assert_eq!(
        kinds,
        [
            Kind::ChangeChain,
            Kind::ChangeChain,
            Kind::Change,
            Kind::NewChain
        ]
    );
    let Proposed::ChangeChain {
        command,
        label,
        steps,
        ..
    } = &found[1].0.what
    else {
        panic!("{:?}", found[1].0)
    };
    assert_eq!(*command, Uuid::from_u128(23));
    assert_eq!((label.as_deref(), steps), (Some("Ship"), &None));
}

#[test]
fn a_command_takes_no_steps_and_a_chain_no_text() {
    let problems = there_find(json!([
        {"project": "Site", "change": "Release", "command": "make", "reason": "n"},
        {"project": "Site", "change": "Release", "inputs": {"TAG": "line"}, "reason": "n"},
        {"project": "Site", "change": "Deploy", "chain": [{"run": "Deploy"}], "reason": "n"}
    ]))
    .unwrap_err();
    let said: Vec<&str> = problems.iter().map(|p| p.problem.as_str()).collect();
    let no_text = "`Release` is a chain on Desktop, with no text or inputs of its own. Give its \
                   steps in \"chain\", or change the command that one of them runs.";
    assert_eq!(said[..2], [no_text; 2]);
    assert_eq!(
        said[2],
        "`Deploy` is a command on Desktop, not a chain. Give its text in \"command\", or \
         propose a new chain with a \"name\" and without \"change\"."
    );
}
