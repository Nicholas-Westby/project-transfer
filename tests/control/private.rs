#![cfg(unix)]
use crate::{
    api_support::api,
    chain_support::{chain, step},
    core_support::wait,
    remote_support::*,
};
use project_transfer::{command_text::CommandText, core::Action};
use serde_json::json;

#[test]
fn hidden_linked_scripts_run_with_private_values_even_inside_chains() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let mut text = CommandText::new(
        "Publish",
        r#"# internal script
test "$CONFIG_PASSWORD" = 'secret$exact' && echo "Ready $INPUT_VERSION""#,
    );
    text.local.hidden = true;
    text.local
        .values
        .insert("CONFIG_PASSWORD".into(), "secret$exact".into());
    pair.host.act(Action::AddSharedFor(
        garden,
        text,
        vec![pair.sandbox_id],
        false,
    ));
    pair.host.settle();
    let id = pair.host.state().project(garden).unwrap().commands[0].id;
    let release = pair.offered_chain(garden, "Release", chain([step(id)]));
    let api = api(&pair.sandbox);
    let (code, list) = api.json("/v1/commands");
    assert_eq!(code, 200);
    let wire = serde_json::to_string(&pair.sandbox.state().remote_commands).unwrap();
    for secret in ["CONFIG_PASSWORD", "secret$exact", "internal script"] {
        assert!(!list.to_string().contains(secret));
        assert!(!wire.contains(secret));
    }
    assert_eq!(list["commands"][0]["obfuscated"], true);
    assert!(list["commands"][0]["command"].is_null());
    assert_eq!(list["commands"][1]["chain"][0]["obfuscated"], true);
    assert_eq!(list["commands"][0]["inputs"][0]["name"], "INPUT_VERSION");
    for (cmd, key) in [(id, "INPUT_VERSION"), (release, "1.INPUT_VERSION")] {
        let (code, ran) = api.run(json!({"command":cmd,"inputs":{(key):"2"}}));
        assert_eq!(code, 200, "{ran}");
        assert!(ran["stdout"].as_str().unwrap().contains("Ready 2"), "{ran}");
        assert_eq!(ran["exit_code"], 0);
        use project_transfer::{core::Outcome, model::groups::Row};
        // The answer can be here before the host noted the end of the run.
        wait(&pair.host, "the run to be over on the host", |s| {
            let run = s.history.recent(garden, Row::Here(cmd)).next();
            run.is_some_and(|r| r.outcome != Outcome::Running)
        });
        for (history, row) in [
            (pair.host.state().history.clone(), Row::Here(cmd)),
            (
                pair.sandbox.state().history.clone(),
                Row::There(pair.host_id, cmd),
            ),
        ] {
            let run = history.recent(garden, row).next().unwrap();
            assert_eq!(run.outcome, Outcome::Exited(0));
            assert!(run.output.lines().any(|l| l.text == "Ready 2"));
            assert_eq!(run.parameters, [(key.into(), "2".into())]);
        }
    }
    assert_eq!(
        api.run(json!({"command":id,"inputs":{"INPUT_VERSION":"2","CONFIG_PASSWORD":"override"}}))
            .0,
        400
    );
    let host = pair.host.state();
    let command = &host.project(garden).unwrap().commands[0];
    assert!(
        project_transfer::remote_commands::as_sent(command)
            .line
            .is_empty()
    );
    assert!(host.shared_commands[0].local.is_some());
    drop(host);

    // Even a full transfer that exchanges the library must omit this entry.
    pair.host
        .act(Action::SetAllows(pair.sandbox_id, crate::core_support::ALL));
    pair.host.settle();
    let (code, body) = api.transfer(json!({"project":"garden","direction":"pull"}));
    assert_eq!(code, 200, "{body}");
    let peer = pair.sandbox.state();
    assert!(peer.shared_commands.is_empty());
    let saved = serde_json::to_string(&peer.projects).unwrap();
    for secret in ["CONFIG_PASSWORD", "secret$exact", "internal script"] {
        assert!(!saved.contains(secret));
    }
}
