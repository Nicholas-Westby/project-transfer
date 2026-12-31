//! The short forms of the control API over real HTTP: names alone, one
//! command with all of its details, the end of what a run printed, and the
//! help by its parts.

use crate::api_support::api;
use crate::pull_support::{garden, host_name, pull};
use crate::remote_support::*;
use serde_json::{Value, json};
use std::time::Instant;

#[test]
fn a_program_reads_the_names_first_and_then_all_of_the_one_it_needs() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let tides = project(&pair.host, dh.path(), "tides");
    pair.offered(garden, "Build it", "echo built");
    pair.offered(garden, "Deploy", "echo $INPUT_ENV");
    pair.offered(tides, "Deploy", "echo tides");
    let api = api(&pair.sandbox);
    let host = pair.host.state().me.name.clone();

    let (status, names) = api.json("/v1/commands?brief");
    let garden_only = json!({"project": "garden", "commands": ["Build it", "Deploy"]});
    let both = json!([garden_only, {"project": "tides", "commands": ["Deploy"]}]);
    let of = |projects: &Value| json!({"computers": [{"computer": host, "projects": projects}]});
    assert_eq!((status, names), (200, of(&both)));
    let (_, names) = api.json("/v1/commands?brief&project=GARDEN");
    assert_eq!(names, of(&json!([garden_only])));

    let one = |query: &str| {
        let (status, list) = api.json(&format!("/v1/commands?{query}"));
        assert_eq!(status, 200, "{list}");
        let all = list["commands"].as_array().unwrap().clone();
        let id = |c: &Value| c["project_id"].as_str().unwrap().to_string();
        all.iter()
            .map(|c| (id(c), c["name"].as_str().unwrap().to_string()))
            .collect::<Vec<_>>()
    };
    let entry = |p: uuid::Uuid, name: &str| (p.to_string(), name.to_string());
    assert_eq!(one("command=build%20it"), [entry(garden, "Build it")]);
    // Of two with one name both are there, each with what tells them apart.
    let deploys = [entry(garden, "Deploy"), entry(tides, "Deploy")];
    assert_eq!(one("command=Deploy"), deploys);
    let query = format!("command=Deploy&project=tides&computer={}", pair.host_id);
    assert_eq!(one(&query), deploys[1..]);
    // Whole entries, as in the whole list.
    let (_, whole) = api.json("/v1/commands");
    let (_, found) = api.json("/v1/commands?command=Build+it");
    assert_eq!(found["commands"][0], whole["commands"][0]);

    let (status, none) = api.json("/v1/commands?command=Publish&project=garden");
    assert_eq!(status, 404);
    assert_eq!(
        none["error"],
        "No paired computer runs a command named `Publish` in `garden` for this computer. GET \
         /v1/commands?brief lists the ones there are."
    );
    let (status, none) = api.json("/v1/commands?computer=Nobody");
    assert_eq!(status, 404, "{none}");
    let (status, odd) = api.json("/v1/commands?name=Deploy");
    let odd = odd["error"].as_str().unwrap();
    assert_eq!(status, 400);
    assert!(
        odd.contains("\"project\", \"command\" and \"brief\""),
        "{odd}"
    );
}

/// Asked for by its computer, a command isn't held up by another one that
/// is switched off, and only a list that could be missing something says
/// who didn't answer.
#[test]
fn a_computer_that_is_off_holds_up_only_who_asks_for_it() {
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let pair = paired_with_api(dirs[0].path(), dirs[1].path());
    let garden = project(&pair.host, dirs[0].path(), "garden");
    pair.offered(garden, "Build", "echo built");
    let other = another(&pair.sandbox, dirs[2].path());
    let away = other.state().me.name.clone();
    drop(other);
    let api = api(&pair.sandbox);

    let (_, names) = api.json("/v1/commands?brief");
    assert_eq!(names["unreachable"], json!([away]), "{names}");
    let started = Instant::now();
    let query = format!("/v1/commands?command=Build&computer={}", pair.host_id);
    let (status, one) = api.json(&query);
    assert_eq!((status, &one["unreachable"]), (200, &json!([])), "{one}");
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
    // A name that nobody has may be one of the computer that is off.
    let (status, none) = api.json("/v1/commands?command=Publish");
    let why = none["error"].as_str().unwrap();
    assert_eq!(status, 502, "{why}");
    assert!(why.contains(&away), "{why}");
}

#[test]
fn a_run_answers_as_much_as_its_program_wants() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    // Alike in a POSIX shell and in PowerShell.
    let lines = "echo one\necho two\necho three\necho four";
    pair.offered(garden, "Count", lines);
    pair.offered(garden, "Fail", "echo no\nexit 3");
    let api = api(&pair.sandbox);

    let (status, short) = api.run(json!({"command": "Count", "brief": true}));
    let all = json!({"exit_code": 0, "stdout": "one\ntwo\nthree\nfour\n"});
    assert_eq!((status, short), (200, all));
    let (_, short) = api.run(json!({"command": "Count", "brief": true, "last_lines": 1}));
    let last = json!({"exit_code": 0, "stdout": "four\n", "lines_left_out": 3});
    assert_eq!(short, last);
    let (_, long) = api.run(json!({"command": "Count", "last_lines": 2}));
    assert_eq!(long["stdout"], "three\nfour\n");
    assert_eq!(long["lines_left_out"], 2);
    assert_eq!(long["command"], "Count");
    let (_, failed) = api.run(json!({"command": "Fail", "brief": true}));
    assert_eq!(failed, json!({"exit_code": 3, "stdout": "no\n"}));
    let (status, odd) = api.run(json!({"command": "Count", "last_lines": -1}));
    assert_eq!(status, 400, "{odd}");
}

#[test]
fn projects_transfers_and_compares_have_a_short_form_too() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let host = host_name(&pair);

    let (_, names) = api.json("/v1/projects?brief");
    let going = json!([{"computer": host, "push": [], "pull": ["garden"]}]);
    assert_eq!(names, json!({"computers": going}));
    let (status, one) = api.json("/v1/projects?project=garden");
    assert_eq!(status, 200, "{one}");
    assert_eq!(one["computers"][0]["projects"][0]["project"], "garden");
    assert_eq!(api.json("/v1/projects?project=pond").0, 404);

    pull(&api);
    let ask = json!({"project": "garden", "brief": true});
    let (status, same) = api.post("/v1/compare", ask.clone());
    assert_eq!((status, &same["same"]), (200, &json!(true)), "{same}");
    assert_eq!(same.as_object().unwrap().len(), 2, "{same}");
    let mut ask = ask;
    ask["direction"] = json!("pull");
    let (status, pulled) = api.transfer(ask);
    assert_eq!((status, &pulled["exit_code"]), (200, &json!(0)));
    assert_eq!(pulled.as_object().unwrap().len(), 2, "{pulled}");
    let (_, again) = api.run(json!({"command": "Pull files", "brief": true}));
    assert_eq!(again["stdout"], pulled["stdout"], "{again}");

    let (_, groups) = api.json("/v1/groups?brief&project=garden");
    let rows = &groups["projects"][0]["ungrouped"];
    assert_eq!(rows[0]["computer"], json!(host), "{groups}");
}

#[test]
fn a_note_is_listed_without_its_text_and_read_by_its_id() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    let save = json!({"action": "save", "name": "Review", "text": "Look at the garden plan."});
    let (_, saved) = api.post("/v1/scratchpad", save);
    let (_, notes) = api.json("/v1/scratchpad?brief");
    let id = &notes["notes"][0]["id"];
    assert_eq!(id, &saved["id"], "{notes} {saved}");
    assert!(!notes.to_string().contains("garden plan"), "{notes}");
    let path = format!("/v1/scratchpad/{}", id.as_str().unwrap());
    let (_, one) = api.json(&path);
    assert_eq!(one["text"], "Look at the garden plan.");
    assert_eq!(one["earlier"], json!([]));
    let (_, one) = api.json(&format!("{path}?brief"));
    assert_eq!(one["text"], "Look at the garden plan.");
    assert_eq!(one.get("earlier"), None, "{one}");
}

/// Left without a word, a program would read all that it asked not to get.
#[test]
fn what_reads_its_body_alone_says_where_brief_goes() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    for path in ["/v1/run", "/v1/transfer", "/v1/compare"] {
        let (status, no) = api.post(&format!("{path}?brief"), json!({"command": "Count"}));
        assert_eq!(status, 400, "{no}");
        let said = no["error"].as_str().unwrap();
        assert!(said.contains("give \"brief\": true in the body"), "{said}");
    }
    for path in [
        "/v1/groups",
        "/v1/notify",
        "/v1/proposals",
        "/v1/scratchpad",
    ] {
        let (status, no) = api.post(&format!("{path}?brief"), json!({}));
        assert_eq!(status, 400, "{no}");
        assert!(no.to_string().contains("nothing after a ?"), "{no}");
    }
    let (status, all) = api.json("/v1/proposals?brief");
    assert_eq!((status, all), (200, json!({"proposals": []})));
    assert_eq!(api.json("/v1/proposals?project=garden").0, 400);
}

/// Without a token, as the whole help is.
#[test]
fn the_help_comes_in_short_or_by_its_parts() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    let (status, whole) = api.get("/v1/help", None);
    let (_, short) = api.get("/v1/help?brief", None);
    assert_eq!(status, 200);
    assert!(
        short.len() * 8 < whole.len(),
        "{} {}",
        short.len(),
        whole.len()
    );
    assert!(short.contains(&pair.sandbox.state().me.name));
    let (_, run) = api.get("/v1/help?topic=run", None);
    assert!(run.starts_with("## Run a command\n"), "{run}");
    assert!(whole.contains(&run));
    for (none, status) in [("nothing", 404), (",", 404), ("", 400)] {
        let path = format!("/v1/help?topic={none}");
        assert_eq!(api.get(&path, None).0, status, "{path}");
    }
}
