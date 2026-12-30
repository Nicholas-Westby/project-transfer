use super::*;
use crate::command_text::{CommandText, Local};
use crate::model::Os;

fn secret(n: u128, name: &str) -> Secret {
    Secret {
        id: Uuid::from_u128(n),
        name: name.into(),
        value: format!("value of {n}"),
    }
}

fn command(line: &str) -> Command {
    let mut c: Command = serde_json::from_value(serde_json::json!({
        "id": Uuid::from_u128(7), "label": "Deploy", "line": line, "created_on": Os::current(),
        "updated_at_ms": 5, "deleted": false,
    }))
    .unwrap();
    remote_commands::configure(&mut c, CommandText::new("Deploy", line).tidied().local);
    c
}

fn project(commands: Vec<Command>) -> Project {
    let mut p: Project = serde_json::from_value(serde_json::json!({
        "id": Uuid::from_u128(1), "name": "garden", "folders": [], "commands": [],
        "primary": Uuid::from_u128(2), "last_transfer": null,
    }))
    .unwrap();
    p.commands = commands;
    p
}

fn pair(name: &str, value: &str) -> (String, String) {
    (name.into(), value.into())
}

#[test]
fn a_name_is_a_variable_that_nothing_else_goes_by() {
    let all = [secret(1, "GITHUB_TOKEN")];
    for name in [
        "CONFIG_TOKEN",
        "_key",
        "Npm2",
        "PATHS",
        "INPUTS",
        "LDAP_KEY",
    ] {
        assert_eq!(secret(2, name).name_problem(&all), None, "{name}");
    }
    for (name, says) in [
        ("", "Enter a name"),
        ("2FA", "start with a letter"),
        ("API KEY", "letters, digits and underscores"),
        ("$TOKEN", "letters, digits and underscores"),
        ("schlüssel", "letters, digits and underscores"),
        ("input_NAME", "what a run asks for"),
        ("Path", "The system uses Path itself"),
        ("LD_PRELOAD", "MY_LD_PRELOAD"),
        ("Chain_Folder", "the chain's own folder"),
        ("github_token", "already a secret called GITHUB_TOKEN"),
    ] {
        let why = secret(2, name).name_problem(&all).unwrap_or_default();
        assert!(why.contains(says), "{name}: {why}");
    }
    assert!(secret(2, &"n".repeat(65)).name_problem(&all).is_some());
    // It keeps its own name, or changes its case.
    assert_eq!(secret(1, "github_token").name_problem(&all), None);
}

#[test]
fn a_value_is_something_that_a_variable_can_hold() {
    let with = |value: &str| Secret {
        value: value.into(),
        ..secret(1, "KEY")
    };
    assert!(with("").value_problem().is_some());
    assert!(with("a\0b").value_problem().is_some());
    assert!(
        with(&"x".repeat(MAX_INPUT_BYTES + 1))
            .value_problem()
            .is_some()
    );
    // A key has lines, and all that is in a value counts.
    assert_eq!(with(" -----BEGIN-----\nabc\n").value_problem(), None);
    assert!(!format!("{:?}", with("hush")).contains("hush"));
}

#[test]
fn a_command_gets_the_secrets_added_to_it_and_no_other() {
    let all = [secret(1, "GITHUB_TOKEN"), secret(2, "CONFIG_KEY")];
    let line = "deploy \"$CONFIG_KEY\" \"$GITHUB_TOKEN\"";
    let mut projects = [project(vec![command(line)])];
    let place = (projects[0].id, projects[0].commands[0].id);
    let env = |p: &[Project]| {
        let c = &p[0].commands[0];
        c.environment(vec![pair("INPUT_X", "1")], &all)
    };
    // Naming one is not enough.
    assert_eq!(
        env(&projects),
        [pair("INPUT_X", "1"), pair("CONFIG_KEY", "")]
    );
    assert_eq!(give(&mut projects, all[1].id, &[place], 9), 1);
    let own = pair("CONFIG_KEY", "value of 2");
    assert_eq!(env(&projects), [pair("INPUT_X", "1"), own.clone()]);
    // One that its script doesn't name still reaches what that starts.
    projects[0].commands[0].line = "deploy".into();
    assert_eq!(env(&projects), [pair("INPUT_X", "1"), own]);
    assert_eq!(users(&projects, all[1].id).len(), 1);
    assert_eq!(give(&mut projects, all[1].id, &[], 9), 1);
    assert_eq!(env(&projects), [pair("INPUT_X", "1")]);
}

/// A value saved for the one command gives way, and so does nothing else.
#[test]
fn a_secret_wins_over_the_commands_own_value_alone() {
    let mut c = command("deploy \"$CONFIG_KEY\"");
    let mut local = c.local();
    local.values.insert("CONFIG_KEY".into(), "own".into());
    local.secrets = [1, 2, 3].map(Uuid::from_u128).to_vec();
    let local = local.for_line(&c.line);
    remote_commands::configure(&mut c, local);
    // As only a file that someone wrote by hand has them.
    let all = [
        secret(1, "CONFIG_KEY"),
        secret(2, "INPUT_X"),
        secret(3, "PATH"),
    ];
    let env = c.environment(vec![pair("INPUT_X", "1")], &all);
    assert_eq!(
        env,
        [pair("INPUT_X", "1"), pair("CONFIG_KEY", "value of 1")]
    );
}

#[test]
fn a_command_with_a_secret_stays_on_this_computer_and_says_nothing_of_it() {
    let mut projects = [project(vec![command("deploy")])];
    let place = (projects[0].id, projects[0].commands[0].id);
    assert!(!remote_commands::kept_here(&projects[0].commands[0]));
    give(&mut projects, Uuid::from_u128(1), &[place], 9);
    let c = &projects[0].commands[0];
    assert!(remote_commands::kept_here(c));
    // So that its deletion wins over the copies other computers hold.
    assert_eq!(c.updated_at_ms, 9);
    let id = Uuid::from_u128(1).to_string();
    assert!(serde_json::to_string(c).unwrap().contains(&id));
    let sent = serde_json::to_string(&remote_commands::as_sent(c)).unwrap();
    assert!(!sent.contains(&id) && sent.contains(r#""deleted":true"#));
    // It goes on staying once it has none: its user lets it travel.
    give(&mut projects, Uuid::from_u128(1), &[], 12);
    let c = &projects[0].commands[0];
    assert!(remote_commands::kept_here(c) && c.local().empty());
    assert_eq!(c.updated_at_ms, 9);
}

#[test]
fn what_runs_no_text_takes_no_secret() {
    let mut chain = command("");
    chain.chain = Some(serde_json::from_str(r#"{"groups":[]}"#).unwrap());
    let mut gone = command("deploy");
    gone.deleted = true;
    let built_in = remote_commands::configuration(crate::backup::Operation::Backup, 1);
    let mut projects = [project(vec![chain, gone, built_in])];
    let to: Vec<_> = projects[0]
        .commands
        .iter()
        .map(|c| (projects[0].id, c.id))
        .collect();
    assert_eq!(give(&mut projects, Uuid::from_u128(1), &to, 9), 0);
}

#[test]
fn a_script_names_a_variable_in_the_words_of_its_shell() {
    for line in [
        "$KEY",
        "${KEY}",
        "$env:KEY",
        "x \"${env:KEY}\"",
        "a=$KEY;b",
        "é$KEY",
    ] {
        assert!(named_in(line, "KEY"), "{line}");
    }
    for line in ["", "$KEYS", "$MY_KEY", "$KEY2 x", "KE Y"] {
        assert!(!named_in(line, "KEY"), "{line}");
    }
    assert_eq!(named_in("$key", "KEY"), cfg!(windows));
    assert!(!named_in("anything", ""));
}

/// A version from before knows no secrets, and one with none writes none.
#[test]
fn host_settings_read_and_write_as_before() {
    let old: Local = serde_json::from_str(r#"{"hidden":true,"values":{"CONFIG_A":"1"}}"#).unwrap();
    assert!(old.secrets.is_empty() && old.hidden);
    let written = serde_json::to_string(&old).unwrap();
    assert!(!written.contains("secrets"), "{written}");
}
