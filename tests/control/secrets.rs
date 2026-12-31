//! A shared secret is for the commands its user added it to, on the
//! computer that has it: another one runs them and reads nothing of it,
//! neither its value nor that there is one.

use crate::api_support::api;
use crate::proposal_support::*;
use crate::remote_support::*;
use project_transfer::core::Action;
use project_transfer::secrets::{Secret, SecretId, read_as};
use serde_json::json;

const VALUE: &str = "s3cret-value";

#[test]
fn a_paired_computer_runs_what_has_a_secret_and_never_hears_of_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let long = |label: &str| {
        let line = format!("echo \"{label} got {} letters\"", length("TOKEN"));
        pair.offered(garden, label, &line)
    };
    let (with, without) = (long("Publish"), long("Lint"));
    let token = Secret {
        id: SecretId::new_v4(),
        name: "TOKEN".into(),
        value: VALUE.into(),
    };
    let to = Some(vec![(garden, with)]);
    pair.host.act(Action::SaveSecret(token.clone(), to));
    pair.host.settle();
    let api = api(&pair.sandbox);
    for (command, name, letters) in [(with, "Publish", VALUE.len()), (without, "Lint", 0)] {
        let (status, ran) = api.run(json!({"command": command}));
        assert_eq!(status, 200, "{ran}");
        let said = format!("{name} got {letters} letters");
        assert!(ran["stdout"].as_str().unwrap().contains(&said), "{ran}");
        assert!(!ran.to_string().contains(VALUE));
    }
    // A program there proposes a change of the text, which it read. What
    // the command gets stays its user's to say.
    let change = json!({
        "project": "garden", "change": "Lint", "reason": "Say more.",
        "command": format!("echo \"now {} letters\"", length("TOKEN")),
    });
    proposed(&api, json!({"items": [change]}));
    let r = waiting(&pair.host);
    decide(&pair.host, &r, &[0], "");
    let (_, ran) = api.run(json!({"command": without}));
    assert!(
        ran["stdout"].as_str().unwrap().contains("now 0 letters"),
        "{ran}"
    );

    // Asked before the state is held, which the API needs as well.
    let mut heard = vec![
        api.json("/v1/commands").1.to_string(),
        api.json("/v1/groups").1.to_string(),
        api.json("/v1/projects").1.to_string(),
    ];
    let s = pair.sandbox.state();
    heard.extend([
        serde_json::to_string(&s.remote_commands).unwrap(),
        serde_json::to_string(&s.projects).unwrap(),
        format!("{:?} {:?} {:?}", s.activity, s.peers, s.remote_projects),
    ]);
    drop(s);
    for text in &heard {
        assert!(!text.contains(VALUE), "{text}");
        assert!(!text.contains(&token.id.to_string()), "{text}");
    }
    let told = format!("{:?}", pair.host.state().activity);
    assert!(told.contains("TOKEN") && !told.contains(VALUE), "{told}");
}

/// What reads how long the variable `name` is, with this system's shell.
fn length(name: &str) -> String {
    match cfg!(windows) {
        true => format!("$({}.Length + 0)", read_as(name)),
        false => format!("${{#{name}}}"),
    }
}
