use super::*;
use crate::input_types::{InputType, TypedInput};
use crate::model::{Command, Folder, InstanceSettings, Os, Project};
use crate::proposals::{Change, NewCommand, ProposedItem};
use crate::remote_commands::{allow, pull_files};
use uuid::Uuid;

pub(in crate::proposals) const LAPTOP: InstanceId = Uuid::from_u128(100);
pub(in crate::proposals) const DESK: InstanceId = Uuid::from_u128(101);
pub(in crate::proposals) const SITE: Uuid = Uuid::from_u128(1);
pub(in crate::proposals) const TOKEN: Uuid = Uuid::from_u128(10);
pub(in crate::proposals) const KEPT: Uuid = Uuid::from_u128(11);

fn command(id: Uuid, label: &str, line: &str, for_whom: &[InstanceId]) -> Command {
    let mut c = Command {
        id,
        label: label.into(),
        line: line.into(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::current(),
        updated_at_ms: 10,
        deleted: false,
        chain: None,
        confirm: false,
        minimum_s: None,
        last_run_hash: None,
        linked_to: None,
        remote: None,
    };
    allow(&mut c, for_whom, 20);
    c
}

pub(in crate::proposals) fn site() -> Project {
    let folder = Folder {
        id: Uuid::from_u128(2),
        name: "site".into(),
        local_path: None,
    };
    let mut token = command(TOKEN, "API token", "./token.sh \"$INPUT_ENV\"", &[LAPTOP]);
    token.input_types = vec![TypedInput {
        var: "INPUT_ENV".into(),
        kind: InputType::builtin("name"),
    }];
    Project {
        id: SITE,
        name: "Site".into(),
        primary: folder.id,
        folders: vec![folder],
        commands: vec![token, command(KEPT, "Deploy", "./deploy.sh", &[DESK])],
        last_transfer: None,
        description: Default::default(),
    }
}

/// This computer's settings as they are at first.
pub(in crate::proposals) fn settings() -> InstanceSettings {
    let json = r#"{"id": "00000000-0000-0000-0000-000000000000", "name": "Desktop",
        "projects_folder": "/dev", "port": 0}"#;
    serde_json::from_str(json).unwrap()
}

fn tag() -> CustomType {
    CustomType {
        id: Uuid::from_u128(7),
        name: "Release tag".into(),
        pattern: r"v\d+".into(),
        ignore_case: false,
        several_lines: false,
        allow_empty: false,
        valid: vec!["v2".into()],
        invalid: vec![],
    }
}

pub(in crate::proposals) fn check(
    items: &[ProposedItem],
    projects: &[Project],
) -> Result<Vec<Item>, Vec<ItemProblem>> {
    let custom = [tag()];
    let here = Here {
        orders: &Default::default(),
        projects,
        custom: &custom,
        from: LAPTOP,
        who: "Laptop",
        me: "Desktop",
        both: &[],
    };
    take_in(items, &here)
}

pub(in crate::proposals) fn new(label: &str, line: &str, inputs: &[(&str, &str)]) -> ProposedItem {
    ProposedItem {
        options: Default::default(),
        project: SITE,
        note: String::new(),
        reason: "So the bot can tag releases.".into(),
        what: Proposed::New {
            label: label.into(),
            line: line.into(),
            description: " Tags a release. ".into(),
            inputs: inputs
                .iter()
                .map(|(v, t)| (v.to_string(), t.to_string()))
                .collect(),
        },
    }
}

pub(in crate::proposals) fn change(command: Uuid, line: Option<&str>, note: &str) -> ProposedItem {
    ProposedItem {
        options: Default::default(),
        project: SITE,
        note: String::new(),
        reason: note.into(),
        what: Proposed::Change {
            command,
            label: None,
            line: line.map(String::from),
            description: None,
            inputs: Vec::new(),
        },
    }
}

pub(in crate::proposals) fn problems(
    result: Result<Vec<Item>, Vec<ItemProblem>>,
) -> Vec<(usize, String)> {
    let all = result.expect_err("taken in");
    all.into_iter().map(|p| (p.item, p.problem)).collect()
}

#[test]
fn a_new_command_is_kept_tidied_with_this_computers_own_types() {
    let item = new(
        "Tag release",
        "git tag \"$INPUT_TAG\" && git push --tags \"$INPUT_REMOTE\"\r\n",
        &[("INPUT_TAG", "release tag"), ("INPUT_REMOTE", "name")],
    );
    let kept = check(&[item], &[site()]).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].state, State::Waiting);
    assert_eq!(kept[0].reason, "So the bot can tag releases.");
    let What::New(n) = &kept[0].what else {
        panic!("{:?}", kept[0].what)
    };
    let want = NewCommand {
        label: "Tag release".into(),
        line: "git tag \"$INPUT_TAG\" && git push --tags \"$INPUT_REMOTE\"".into(),
        description: "Tags a release.".into(),
        types: vec![
            TypedInput {
                var: "INPUT_TAG".into(),
                kind: InputType::Custom(tag()),
            },
            TypedInput {
                var: "INPUT_REMOTE".into(),
                kind: InputType::builtin("name"),
            },
        ],
    };
    assert_eq!(*n, want);
}

/// All that a program on an older version can say.
#[test]
fn a_note_does_where_an_older_version_gives_no_reason() {
    let mut item = change(TOKEN, Some("./token.sh"), "");
    let why = problems(check(std::slice::from_ref(&item), &[site()]));
    assert!(why[0].1.contains("\"reason\""), "{why:?}");
    item.note = " Asks for no environment. ".into();
    let kept = check(&[item], &[site()]).unwrap();
    assert_eq!(
        (&*kept[0].note, &*kept[0].reason),
        ("Asks for no environment.", "")
    );
}

#[test]
fn a_proposal_holds_one_to_ten_items() {
    assert!(count(0).unwrap().contains("no items"));
    assert_eq!(count(1), None);
    assert_eq!(count(10), None);
    assert!(count(11).unwrap().contains("at most 10"));
}

#[test]
fn every_bad_item_is_named_and_nothing_is_taken_in() {
    let mut elsewhere = new("Lint", "make lint", &[]);
    elsewhere.project = Uuid::from_u128(99);
    let items = [
        new("Lint", "make lint", &[]),
        elsewhere,
        new("Tag", "git tag \"$INPUT_TAG\"", &[("INPUT_TAG", "semver")]),
        new("Tag", "git tag \"$INPUT_TAG\"", &[("INPUT_TAGS", "name")]),
        new("Bell", "echo \u{7}", &[]),
    ];
    let said = problems(check(&items, &[site()]));
    let at: Vec<usize> = said.iter().map(|(n, _)| *n).collect();
    assert_eq!(at, [1, 2, 3, 4]);
    assert!(said[0].1.contains("no such project"), "{}", said[0].1);
    let types = &said[1].1;
    assert!(
        types.contains("no type of input called `semver`"),
        "{types}"
    );
    assert!(
        types.contains("`integer`") && types.contains("`Release tag`"),
        "{types}"
    );
    assert!(
        said[2].1.starts_with("INPUT_TAGS isn't an input"),
        "{}",
        said[2].1
    );
    assert!(
        said[2].1.contains("Its inputs: INPUT_TAG."),
        "{}",
        said[2].1
    );
    assert!(said[3].1.contains("U+0007"), "{}", said[3].1);
}

#[test]
fn a_change_is_to_a_command_this_computer_runs_for_the_one_proposing() {
    let fix = change(
        TOKEN,
        Some("./token.sh --ttl 15m \"$INPUT_ENV\""),
        "Shorter tokens.",
    );
    let kept = check(&[fix], &[site()]).unwrap();
    let What::Change(c) = &kept[0].what else {
        panic!("{:?}", kept[0].what)
    };
    let want = Change {
        command: TOKEN,
        line: Some("./token.sh --ttl 15m \"$INPUT_ENV\"".into()),
        ..Default::default()
    };
    assert_eq!(*c, want);
    // Deploy runs for another computer only.
    let other = change(KEPT, Some("./deploy.sh --fast"), "Faster.");
    let said = problems(check(&[other], &[site()]));
    assert!(
        said[0]
            .1
            .contains("doesn't run that command for this computer")
    );
}

#[test]
fn a_change_says_what_changed_and_changes_something() {
    let said = problems(check(&[change(TOKEN, Some("./x.sh"), "")], &[site()]));
    assert!(said[0].1.contains("\"reason\""), "{}", said[0].1);
    let same = change(TOKEN, Some("./token.sh \"$INPUT_ENV\""), "Same.");
    let said = problems(check(&[same], &[site()]));
    assert!(said[0].1.starts_with("It changes nothing"), "{}", said[0].1);
    let empty = change(TOKEN, None, "Nothing.");
    let said = problems(check(&[empty], &[site()]));
    assert!(
        said[0].1.contains("Give the command's new"),
        "{}",
        said[0].1
    );
    let twice = [
        change(TOKEN, Some("./a.sh"), "One."),
        change(TOKEN, Some("./b.sh"), "Two."),
    ];
    let said = problems(check(&twice, &[site()]));
    assert_eq!(said[0].0, 1);
}

#[test]
fn a_change_of_types_names_some_inputs_and_keeps_the_others() {
    let mut fix = change(
        TOKEN,
        Some("./token.sh \"$INPUT_ENV\" \"$INPUT_TTL\""),
        "TTL.",
    );
    if let Proposed::Change { inputs, .. } = &mut fix.what {
        inputs.push(("INPUT_TTL".into(), "integer".into()));
    }
    let kept = check(&[fix], &[site()]).unwrap();
    let What::Change(c) = &kept[0].what else {
        panic!()
    };
    let ttl = TypedInput {
        var: "INPUT_TTL".into(),
        kind: InputType::builtin("integer"),
    };
    assert_eq!(c.types, vec![ttl]);
    // "text" takes a type away: it is what an input is without one.
    let mut loose = change(TOKEN, None, "Any environment.");
    if let Proposed::Change { inputs, .. } = &mut loose.what {
        inputs.push(("INPUT_ENV".into(), "text".into()));
    }
    let kept = check(&[loose], &[site()]).unwrap();
    let What::Change(c) = &kept[0].what else {
        panic!()
    };
    assert_eq!(c.types[0].kind, InputType::builtin("text"));
}

#[test]
fn pull_files_is_asked_for_once_where_there_is_none() {
    let ask = ProposedItem {
        options: Default::default(),
        project: SITE,
        note: String::new(),
        reason: String::new(),
        what: Proposed::PullFiles,
    };
    let kept = check(std::slice::from_ref(&ask), &[site()]).unwrap();
    assert_eq!(kept[0].what, What::PullFiles);
    let said = problems(check(&[ask.clone(), ask.clone()], &[site()]));
    assert_eq!(said[0].0, 1);
    let mut has = site();
    has.commands.push(pull_files(&[DESK], 5));
    let said = problems(check(&[ask], &[has]));
    assert!(said[0].1.contains("has Pull files on Desktop already"));
}

#[test]
fn pull_files_takes_no_change() {
    let mut has = site();
    let pull = pull_files(&[LAPTOP], 5);
    let id = pull.id;
    has.commands.push(pull);
    let said = problems(check(&[change(id, Some("cat x"), "Hm.")], &[has]));
    let why = &said[0].1;
    assert!(why.contains("doesn't run that command"), "{why}");
}
