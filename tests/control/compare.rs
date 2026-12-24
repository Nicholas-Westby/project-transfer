//! A program sees what differs between this computer's copy of a project
//! and a paired computer's, file by file, wherever a transfer between them
//! would be allowed, and nothing changes on either.

use crate::api_support::api;
use crate::core_support::{ALL, wait};
use crate::pull_support::*;
use crate::remote_support::*;
use project_transfer::core::Action;
use serde_json::{Value, json};
use std::time::Duration;

fn compare(api: &crate::api_support::Api, project: &str) -> (u16, Value) {
    api.post("/v1/compare", json!({ "project": project }))
}

/// Long enough apart that two writes get times of their own.
fn later() {
    std::thread::sleep(Duration::from_millis(30));
}

#[test]
fn a_program_sees_what_changed_on_each_computer_and_neither_changes() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let host = host_name(&pair);
    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    pair.host.settle();
    project(&pair.sandbox, ds.path(), "notes");
    let mine = ds.path().join("src").join("notes");
    write(mine.join("plan.txt"), "beds");
    write(mine.join("old.txt"), "old");
    write(mine.join("both.txt"), "same");
    let api = api(&pair.sandbox);

    let (status, a) = compare(&api, "notes");
    assert_eq!(status, 200, "{a}");
    let sides = (&a["here"], &a["there"], &a["push"], &a["pull"]);
    assert_eq!(
        sides,
        (&json!(true), &json!(false), &json!(true), &json!(false))
    );
    let said = a["stdout"].as_str().unwrap();
    let first = format!("{host} doesn't have `notes` yet. A push would send it 3 files.\n");
    assert!(said.starts_with(&first), "{said}");

    let (status, pushed) = api.transfer(json!({ "direction": "push", "project": "notes" }));
    assert_eq!((status, &pushed["exit_code"]), (200, &json!(0)), "{pushed}");
    let theirs = folders_of(&pushed["pushed"]["folders"])[0].1.clone();
    let (status, a) = compare(&api, "notes");
    assert_eq!((status, &a["same"]), (200, &json!(true)), "{a}");
    let matches = format!("`notes` on this computer matches the copy on {host}.\n");
    assert_eq!(a["stdout"], matches.as_str());

    later();
    write(theirs.join("data/new.csv"), "4,5,6");
    std::fs::remove_file(theirs.join("old.txt")).unwrap();
    write(theirs.join("both.txt"), "there's");
    later();
    write(mine.join("plan.txt"), "beds and a pond");
    write(mine.join("both.txt"), "here's, later");
    let before = (tree(&mine), tree(&theirs));
    let (status, a) = compare(&api, "notes");
    assert_eq!(
        (status, &a["same"], &a["recorded"]),
        (200, &json!(false), &json!(true)),
        "{a}"
    );
    assert_eq!(
        a["changed_here"],
        json!({
            "count": 2,
            "added": [],
            "changed": ["notes/both.txt", "notes/plan.txt"],
            "removed": [],
            "description": false,
        })
    );
    assert_eq!(
        a["changed_there"],
        json!({
            "count": 2,
            "added": ["notes/data/new.csv"],
            "changed": [],
            "removed": ["notes/old.txt"],
            "description": false,
        })
    );
    assert_eq!(a["changed_on_both"], json!(["notes/both.txt"]));
    let said = a["stdout"].as_str().unwrap();
    for line in [
        format!(
            "Changed since the last transfer between them: 2 files on this computer, and 2 \
             files on {host}.\n"
        ),
        format!("On {host}:\n  notes/data/new.csv: added\n  notes/old.txt: removed\n"),
        format!(
            "A pull would bring the changes on {host} here and undo the 2 files changed on this \
             computer.\n"
        ),
    ] {
        assert!(said.contains(&line), "missing {line:?} in:\n{said}");
    }
    assert_eq!(
        (tree(&mine), tree(&theirs)),
        before,
        "a compare changes nothing"
    );

    // A folder gone from here, maybe on a drive unplugged, isn't counted
    // as emptied: asking again won't help until its user finds it.
    std::fs::remove_dir_all(&mine).unwrap();
    let (status, a) = compare(&api, "notes");
    assert_eq!(status, 409, "{a}");
    let why = a["error"].as_str().unwrap();
    let gone = why.contains("isn't at ") && why.contains("on this computer any more");
    assert!(gone, "{why}");
}

#[test]
fn a_compare_goes_only_where_a_transfer_could() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let host = host_name(&pair);
    garden(&pair, dh.path());
    project(&pair.sandbox, ds.path(), "notes");
    let api = api(&pair.sandbox);

    // Only here, and the host lets this computer push nothing.
    let (status, a) = compare(&api, "notes");
    assert_eq!(status, 403, "{a}");
    let why = a["error"].as_str().unwrap();
    let start = format!("{host} doesn't have `notes`, and doesn't let this computer push to it");
    assert!(why.starts_with(&start), "{why}");

    // The host's garden goes by Pull files alone, which a compare reads by.
    let (status, a) = compare(&api, "garden");
    assert_eq!(status, 200, "{a}");
    let sides = (&a["here"], &a["there"], &a["push"], &a["pull"]);
    assert_eq!(
        sides,
        (&json!(false), &json!(true), &json!(false), &json!(true))
    );
    assert_eq!(
        a["stdout"],
        format!(
            "This computer doesn't have `garden` yet. A pull would bring 2 files from {host}.\n\
             On {host}:\n  garden/data/fetched.csv: added\n  garden/plan.txt: added\n"
        )
    );

    let (status, a) = compare(&api, "pond");
    assert_eq!(status, 404, "{a}");
    let none = format!("Neither this computer nor {host} has a project `pond`.");
    assert!(a["error"].as_str().unwrap().starts_with(&none), "{a}");
    let (status, a) = api.get("/v1/compare", Some(&api.token));
    assert_eq!(status, 405, "{a}");

    pair.sandbox.act(Action::SetControlTransfers(false));
    pair.sandbox.settle();
    let (status, a) = compare(&api, "garden");
    assert_eq!(status, 403, "{a}");
    let why = a["error"].as_str().unwrap();
    assert!(
        why.contains("\"Let programs push and pull projects\" is off"),
        "{why}"
    );
}

/// Each computer reads its own copy, and the same words could be of
/// either, so an error says which computer it happened on.
#[cfg(unix)]
#[test]
fn a_compare_that_fails_says_which_computer_it_happened_on() {
    use std::os::unix::fs::PermissionsExt;
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let host = host_name(&pair);
    let (_, theirs) = garden(&pair, dh.path());
    project(&pair.sandbox, ds.path(), "garden");
    let mine = ds.path().join("src").join("garden");
    std::fs::create_dir_all(mine.join("data")).unwrap();
    let api = api(&pair.sandbox);
    let places = [
        (theirs.join("data"), format!(" This happened on {host}.")),
        (mine.join("data"), " This happened on this computer.".into()),
    ];
    for (shut, place) in places {
        let mode = |m| std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(m));
        mode(0o000).unwrap();
        // Whoever runs the tests as root reads the folder all the same.
        let root = std::fs::read_dir(&shut).is_ok();
        let (status, a) = compare(&api, "garden");
        mode(0o755).unwrap();
        if root {
            return;
        }
        assert_eq!(status, 502, "{a}");
        let why = a["error"].as_str().unwrap();
        assert!(why.ends_with(&place), "{why}");
    }
}

/// A compare reads the other computer's copy, which a file command that
/// needs approval lets nobody do unasked. Asked for none, that computer
/// turned the compare away in words for one it had never allowed.
#[test]
fn a_compare_by_a_file_command_that_needs_approval_asks_for_it() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (p, _) = garden(&pair, dh.path());
    let api = api(&pair.sandbox);
    let grant = |push: bool, computers, gated| {
        let grant = project_transfer::core::FileGrant {
            minimum_s: None,
            computers,
            gated,
            description: String::new(),
        };
        pair.host.act(Action::ConfigureFiles(p, push, grant));
        pair.host.settle();
    };
    let asked = |approve: bool| {
        std::thread::scope(|scope| {
            let job = scope.spawn(|| compare(&api, "garden"));
            wait(&pair.host, "the approval request", |s| {
                !s.approvals.is_empty()
            });
            let ask = pair.host.state().approvals[0].clone();
            pair.host.act(Action::AnswerRun(ask.id, approve));
            (ask.command.label.clone(), job.join().unwrap())
        })
    };
    // A push goes only to a project both have.
    pull(&api);
    // Pull files alone, then Push files alone.
    for push in [false, true] {
        grant(!push, vec![], false);
        grant(push, vec![pair.sandbox_id], true);
        let name = if push { "Push files" } else { "Pull files" };
        let (by, (status, a)) = asked(true);
        assert_eq!((by.as_str(), status), (name, 200), "{a}");
        assert_eq!((&a["push"], &a["pull"]), (&json!(push), &json!(!push)));
        assert_eq!(a["same"], true, "{a}");
        let (_, (status, a)) = asked(false);
        assert_eq!(status, 502, "{a}");
        let said = a["error"].as_str().unwrap();
        assert!(said.ends_with(" denied the request."), "{said}");
        assert!(!said.contains("permissions"), "{said}");
    }
    // A grant that needs no approval reads the same, so nobody is asked.
    grant(false, vec![pair.sandbox_id], false);
    assert_eq!(compare(&api, "garden").0, 200);
    assert!(pair.host.state().approvals.is_empty());
}
