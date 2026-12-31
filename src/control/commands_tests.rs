use super::*;
use crate::model::Os;
use crate::remote_commands::MAX_INPUT_BYTES;
use serde_json::json;
use uuid::Uuid;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn offered(computer: (u128, &str), project: (u128, &str), cmd: (u128, &str, &str)) -> Offered {
    Offered {
        computer: id(computer.0),
        computer_name: computer.1.into(),
        command: RemoteCommand {
            gated: false,
            project: id(project.0),
            project_name: project.1.into(),
            id: id(cmd.0),
            label: cmd.1.into(),
            line: cmd.2.into(),
            description: format!("What {} is for", cmd.1),
            input_types: Vec::new(),
            os: Os::Linux,
            builtin: None,
            app: None,
            chain: None,
        },
    }
}

const HOST: (u128, &str) = (1, "Host");
const LAPTOP: (u128, &str) = (2, "Laptop");

fn all() -> Vec<Offered> {
    vec![
        offered(HOST, (10, "garden"), (100, "Token", "gh auth token")),
        offered(
            HOST,
            (11, "tides"),
            (101, "Deploy", "./deploy.sh \"$INPUT_ENV\""),
        ),
        offered(LAPTOP, (10, "garden"), (102, "Deploy", "make deploy")),
    ]
}

fn want(command: &str) -> Want {
    Want {
        command: command.into(),
        computer: None,
        project: None,
    }
}

fn failed(r: Result<&Offered, Reply>) -> (u16, String) {
    let reply = r.expect_err("one was picked");
    let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
    (reply.status, body["error"].as_str().unwrap().to_string())
}

#[test]
fn a_command_is_listed_with_what_a_program_needs_to_choose_it() {
    let listed = listed(&all()[1]);
    assert_eq!(
        listed,
        json!({
            "id": id(101),
            "name": "Deploy",
            "description": "What Deploy is for",
            "command": "./deploy.sh \"$INPUT_ENV\"",
            "inputs": [{
                "name": "INPUT_ENV",
                "label": "Env",
                "type": "text",
                "type_name": "Any text",
                "required": false,
                "accepts": "Anything at all. It may be empty or have several lines.",
                "valid": ["Fix the login page", "v2.4 (beta)"],
                "invalid": [],
            }],
            "computer": "Host",
            "computer_id": id(1),
            "project": "tides",
            "project_id": id(11),
            "runs_on": "Linux",
        })
    );
}

#[test]
fn a_command_is_picked_by_its_id_or_its_name() {
    let all = all();
    assert_eq!(pick(&all, &want("Token")).unwrap().command.id, id(100));
    assert_eq!(pick(&all, &want(" token ")).unwrap().command.id, id(100));
    let by_id = id(101).to_string();
    assert_eq!(pick(&all, &want(&by_id)).unwrap().command.id, id(101));
    assert_eq!(
        pick(&all, &want(&by_id.to_uppercase())).unwrap().command.id,
        id(101)
    );
}

/// Ids are chosen by the computer that keeps a command, and a name can
/// be anything, another command's id included.
#[test]
fn an_id_names_only_the_command_that_has_it() {
    let mut all = all();
    let token = id(100).to_string();
    all.push(offered(LAPTOP, (10, "garden"), (103, &token, "cat")));
    assert_eq!(pick(&all, &want(&token)).unwrap().command.id, id(100));
    // The same goes for the computer and the project it names.
    let host = id(1).to_string();
    all.push(offered((3, &host), (10, "garden"), (104, "Deploy", "true")));
    let on_host = Want {
        computer: Some(host),
        ..want("Deploy")
    };
    assert_eq!(pick(&all, &on_host).unwrap().command.id, id(101));
}

#[test]
fn a_name_two_commands_share_needs_the_computer_or_the_project() {
    let all = all();
    let (status, why) = failed(pick(&all, &want("Deploy")));
    assert_eq!(status, 409);
    assert_eq!(
        why,
        "`Deploy` is the name of 2 commands: on Host in `tides`, and on Laptop in `garden`. \
         Add \"computer\" or \"project\" to say which, or give the command's id."
    );
    let on = |computer: Option<&str>, project: Option<&str>| Want {
        computer: computer.map(str::to_string),
        project: project.map(str::to_string),
        ..want("Deploy")
    };
    assert_eq!(
        pick(&all, &on(Some("laptop"), None)).unwrap().command.id,
        id(102)
    );
    assert_eq!(
        pick(&all, &on(None, Some("tides"))).unwrap().command.id,
        id(101)
    );
    let host = id(1).to_string();
    assert_eq!(
        pick(&all, &on(Some(&host), None)).unwrap().command.id,
        id(101)
    );
    let garden = id(10).to_string();
    assert_eq!(
        pick(&all, &on(None, Some(&garden))).unwrap().command.id,
        id(102)
    );
}

#[test]
fn a_command_nobody_runs_for_this_computer_is_not_found() {
    let all = all();
    let (status, why) = failed(pick(&all, &want("Publish")));
    assert_eq!(status, 404);
    assert_eq!(
        why,
        "No paired computer runs a command named `Publish` for this computer. \
         GET /v1/commands?brief lists the ones there are."
    );
    let elsewhere = Want {
        computer: Some("Laptop".into()),
        ..want("Token")
    };
    let (status, why) = failed(pick(&all, &elsewhere));
    assert_eq!(status, 404);
    assert!(why.contains("named `Token` on `Laptop`"), "{why}");
}

fn given(v: serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
    v.as_object().unwrap().clone()
}

#[test]
fn values_go_to_the_inputs_the_command_names() {
    let deploy = &all()[1].command;
    let env = |v| inputs_for(deploy, &given(v)).map(|g| g.values);
    let want = vec![("INPUT_ENV".to_string(), "staging".to_string())];
    assert_eq!(env(json!({ "INPUT_ENV": "staging" })).unwrap(), want);
    // The name without its prefix, in any case, is the same input.
    assert_eq!(env(json!({ "env": "staging" })).unwrap(), want);
}

/// To a shell `$INPUT_Tag` and `$INPUT_TAG` are two variables.
#[test]
fn inputs_that_differ_only_in_case_are_told_apart_by_their_exact_names() {
    let line = "release \"$INPUT_Tag\" \"$INPUT_TAG\"";
    let cmd = offered(HOST, (10, "garden"), (103, "Release", line)).command;
    let env = inputs_for(&cmd, &given(json!({ "INPUT_Tag": "a", "TAG": "b" })));
    let env = env.unwrap().values;
    let want = [("INPUT_Tag", "a"), ("INPUT_TAG", "b")].map(|(k, v)| (k.into(), v.into()));
    assert_eq!(env, want);
    let reply = inputs_for(&cmd, &given(json!({ "tag": "a" }))).unwrap_err();
    let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(reply.status, 400);
    assert_eq!(
        body["error"],
        "`Release` has several inputs that `tag` could be: INPUT_Tag, INPUT_TAG. Name the one \
         you mean exactly."
    );
}

/// One of two values would be dropped without a word.
#[test]
fn an_input_given_twice_under_two_spellings_is_refused() {
    let deploy = &all()[1].command;
    let twice = given(json!({ "env": "staging", "INPUT_ENV": "production" }));
    let reply = inputs_for(deploy, &twice).unwrap_err();
    let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(reply.status, 400);
    assert_eq!(
        body["error"],
        "INPUT_ENV is given twice, as `INPUT_ENV` and `env`. Give it once."
    );
}

#[test]
fn a_value_missing_misnamed_or_not_text_is_said_before_anything_runs() {
    let deploy = &all()[1].command;
    let why = |v| {
        let reply = inputs_for(deploy, &given(v)).unwrap_err();
        let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
        assert_eq!(reply.status, 400);
        body["error"].as_str().unwrap().to_string()
    };
    assert_eq!(
        why(json!({})),
        "`Deploy` needs a value for INPUT_ENV. Give it under \"inputs\", or \"\" to leave it empty."
    );
    assert_eq!(
        why(json!({ "INPUT_ENV": "staging", "INPUT_TAG": "v1" })),
        "`Deploy` has no input named `INPUT_TAG`. Its inputs: INPUT_ENV."
    );
    assert_eq!(
        why(json!({ "INPUT_ENV": 3 })),
        "The value for INPUT_ENV must be a string."
    );
    let token = &all()[0].command;
    let reply = inputs_for(token, &given(json!({ "x": "y" }))).unwrap_err();
    let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(
        body["error"],
        "`Token` has no input named `x`. It takes no inputs."
    );
}

#[test]
fn a_value_too_long_to_send_is_said_before_anything_runs() {
    let deploy = &all()[1].command;
    let most = "x".repeat(MAX_INPUT_BYTES);
    assert!(inputs_for(deploy, &given(json!({ "INPUT_ENV": most }))).is_ok());
    let long = "x".repeat(MAX_INPUT_BYTES + 1);
    let reply = inputs_for(deploy, &given(json!({ "INPUT_ENV": long }))).unwrap_err();
    let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(reply.status, 400);
    assert_eq!(
        body["error"],
        "The value for INPUT_ENV is over 16 KiB, the most an input takes. Send a shorter one."
    );
}

#[test]
fn a_value_no_command_can_be_given_is_said_before_anything_runs() {
    let deploy = &all()[1].command;
    let reply = inputs_for(deploy, &given(json!({ "INPUT_ENV": "a\0b" }))).unwrap_err();
    let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(reply.status, 400);
    assert_eq!(
        body["error"],
        "The value for INPUT_ENV can't hold U+0000, a character that doesn't show and that no \
         command can be given. Remove it, or type the value again. GET /v1/commands?command=<its name or id> lists what \
         each input takes."
    );
}

/// A program names a computer, project or command as it reads: what
/// shows nothing in either name aside.
#[test]
fn a_name_given_matches_whatever_shows_nothing_in_either() {
    let it = id(7);
    assert!(names("desk", "De\u{200B}sk", it));
    assert!(names("De\u{202E}sk", "Desk", it));
    assert!(!names("\u{200B}", "\u{200B}", it));
    assert!(names(&it.to_string(), "Desk", it));
}
