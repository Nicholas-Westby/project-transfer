//! A status-only grant works between paired instances with no file rights.
use crate::{api_support::api, core_support::wait, remote_support::*};
use project_transfer::core::{Action, FileGrant};
use serde_json::json;
use std::fs;

#[test]
fn transfer_status_reports_a_direction_without_transferring_or_listing_files() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let there = dh.path().join("src/garden");
    let here = ds.path().join("src/garden");
    let grant = |computers| {
        pair.host.act(Action::ConfigureStatus(
            garden,
            FileGrant {
                computers,
                ..Default::default()
            },
        ));
        pair.host.settle();
    };
    grant(vec![pair.sandbox_id]);
    let api = api(&pair.sandbox);
    let (_, list) = api.json("/v1/commands");
    let c = &list["commands"][0];
    assert_eq!(c["builtin"], "transfer_status", "{list}");
    assert!(c.get("folders").is_none());
    let id = pair.host.state().project(garden).unwrap().commands[0].id;
    let ask = || api.run(json!({"command":id}));
    let check = |direction: Option<&str>| {
        let (code, r) = ask();
        assert_eq!(code, 200, "{r}");
        assert_eq!(r["exit_code"], 0);
        assert_eq!(r["transfer_needed"], direction.is_some(), "{r}");
        assert_eq!(r["direction"], json!(direction), "{r}");
        assert!(!r.to_string().contains("confidential"));
        assert!(!r.to_string().contains("secret"));
        assert!(r.get("folders").is_none());
    };
    fs::write(there.join("confidential.txt"), "secret").unwrap();
    check(Some("pull"));
    assert!(!here.exists());
    project(&pair.sandbox, ds.path(), "garden");
    check(Some("pull"));
    assert!(!here.join("confidential.txt").exists());
    fs::write(here.join("confidential.txt"), "secret").unwrap();
    fs::create_dir_all(here.join("target")).unwrap();
    fs::write(here.join("target/cache"), "extra").unwrap();
    check(None);
    fs::write(here.join("local"), "new").unwrap();
    check(Some("push"));
    use project_transfer::{core::Outcome, model::groups::Row};
    wait(&pair.host, "history of four status checks", |s| {
        s.history.recent(garden, Row::Here(id)).count() == 4
    });
    let host = pair.host.state().history.clone();
    let sandbox = pair.sandbox.state().history.clone();
    let asked = Row::There(pair.host_id, id);
    for (history, row) in [(&host, Row::Here(id)), (&sandbox, asked)] {
        let checks: Vec<_> = history.recent(garden, row).collect();
        assert_eq!(checks.len(), 4);
        assert!(
            checks
                .iter()
                .all(|r| r.parameters.is_empty() && r.outcome == Outcome::Completed)
        );
    }
    // What each check found is for the computer that asked.
    let last = sandbox.recent(garden, asked).next().unwrap();
    let found: Vec<_> = last.output.lines().map(|l| l.text.as_str()).collect();
    let push = format!(
        "Transfer needed. Likely direction is push, from this computer to {}.",
        pair.host.state().me.name
    );
    assert_eq!(found, [push]);
    let theirs = host.recent(garden, Row::Here(id));
    assert!(theirs.into_iter().all(|r| r.output.is_empty()));
    assert!(!there.join("local").exists());
    assert!(
        pair.host
            .state()
            .project(garden)
            .unwrap()
            .last_transfer
            .is_none()
    );
    assert_ne!(api.post("/v1/compare", json!({"project":"garden"})).0, 200);
    for d in ["push", "pull"] {
        assert_ne!(
            api.transfer(json!({"direction":d,"project":"garden"})).0,
            200
        );
    }
    assert_eq!(
        api.run(json!({"command":id,"inputs":{"file":"confidential.txt"}}))
            .0,
        400
    );
    pair.run(garden, id, &[]);
    let done = pair.finished(id);
    assert!(printed(&done)[0].1.contains("push"), "{done:?}");
    // Which copies they looked at, the sheet says once, above them all.
    let history = pair.sandbox.state().history.clone();
    let runs = history.recent(garden, Row::There(pair.host_id, id));
    let mut by: Vec<&str> = runs.map(|r| r.source.as_str()).collect();
    by.sort_unstable();
    let program = "Control API";
    assert_eq!(by, [program, program, program, program, "You"]);
    pair.sandbox.act(Action::SetControlTransfers(false));
    pair.sandbox.settle();
    assert_eq!(ask().0, 403);
    assert_eq!(api.json("/v1/commands").1["commands"], json!([]));
    pair.sandbox.act(Action::SetControlTransfers(true));
    pair.sandbox.settle();
    grant(vec![]);
    assert_ne!(ask().0, 200);
}

#[test]
fn a_gated_status_check_asks_each_time() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    pair.host.act(Action::ConfigureStatus(
        garden,
        FileGrant {
            computers: vec![pair.sandbox_id],
            gated: true,
            ..Default::default()
        },
    ));
    pair.host.settle();
    let api = api(&pair.sandbox);
    for approve in [false, true] {
        std::thread::scope(|scope| {
            let job = scope.spawn(|| api.run(json!({"command":"Transfer status"})));
            wait(&pair.host, "the approval request", |s| {
                !s.approvals.is_empty()
            });
            let ask = pair.host.state().approvals[0].clone();
            assert_eq!(ask.command.label, "Transfer status");
            pair.host.act(Action::AnswerRun(ask.id, approve));
            let (code, r) = job.join().unwrap();
            assert_eq!(code == 200, approve, "{code} {r}");
        });
    }
}

#[test]
fn status_uses_the_last_transfer_to_recognize_a_removal() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (garden, folder) = crate::pull_support::garden(&pair, dh.path());
    pair.host.act(Action::ConfigureStatus(
        garden,
        FileGrant {
            computers: vec![pair.sandbox_id],
            ..Default::default()
        },
    ));
    pair.host.settle();
    let api = api(&pair.sandbox);
    let (code, body) = api.run(json!({"command":"Pull files"}));
    assert_eq!(code, 200, "{body}");
    let here = std::path::PathBuf::from(body["pulled"]["folders"][0]["path"].as_str().unwrap());
    let check = || api.run(json!({"command":"Transfer status"})).1;
    let same = check();
    assert_eq!(same["transfer_needed"], false, "{same}");
    fs::remove_file(here.join("plan.txt")).unwrap();
    let removed = check();
    assert_eq!(removed["direction"], "push", "{removed}");
    assert!(folder.join("plan.txt").exists());
}

#[test]
fn the_two_read_only_commands_have_separate_rate_limits_on_the_host() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let grant = FileGrant {
        computers: vec![pair.sandbox_id],
        minimum_s: std::num::NonZeroU32::new(600),
        ..Default::default()
    };
    pair.host
        .act(Action::ConfigureStatus(garden, grant.clone()));
    pair.host
        .act(Action::ConfigureCompare(garden, grant.clone()));
    pair.host.settle();
    let api = api(&pair.sandbox);
    let run = |label| api.run(json!({"command":label, "timeout_seconds":30}));
    for command in ["Transfer status", "Compare project"] {
        let (code, body) = run(command);
        assert_eq!(code, 200, "{body}");
        // Too soon is no fault of either computer: the program is told
        // how long to wait, as for a notification that came too soon.
        let (code, body) = run(command);
        assert_eq!(code, 429, "{body}");
        assert!(
            body["error"].as_str().unwrap().contains("rate limit"),
            "{body}"
        );
        let wait = body["retry_after_seconds"].as_u64().unwrap();
        assert!((1..=600).contains(&wait), "{body}");
    }
    // Turning on approvals doesn't reset the timer or spend an approval
    // on a request that cannot yet run.
    pair.host.act(Action::ConfigureStatus(
        garden,
        FileGrant {
            gated: true,
            ..grant.clone()
        },
    ));
    pair.host.settle();
    let (_, body) = run("Transfer status");
    assert!(
        body["error"].as_str().unwrap().contains("rate limit"),
        "{body}"
    );
    assert!(pair.host.state().approvals.is_empty());
    pair.host.act(Action::ConfigureStatus(
        garden,
        FileGrant {
            minimum_s: None,
            ..grant
        },
    ));
    pair.host.settle();
    assert_eq!(run("Transfer status").0, 200);
}
