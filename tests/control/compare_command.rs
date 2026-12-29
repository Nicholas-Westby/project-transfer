use crate::{api_support::api, core_support::wait, remote_support::*};
use project_transfer::core::{Action, FileGrant};
use serde_json::json;
use std::fs;

#[test]
fn compare_lists_differences_without_transfer_rights_or_file_contents() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let grant = |computers, gated| {
        pair.host.act(Action::ConfigureCompare(
            garden,
            FileGrant {
                computers,
                gated,
                ..Default::default()
            },
        ));
        pair.host.settle();
    };
    grant(vec![pair.sandbox_id], false);
    let api = api(&pair.sandbox);
    let list = api.json("/v1/commands").1;
    assert_eq!(list["commands"][0]["builtin"], "compare_project", "{list}");
    let id = pair.host.state().project(garden).unwrap().commands[0].id;
    let run = || api.run(json!({"command":id}));
    let here = ds.path().join("src/garden");
    let there = dh.path().join("src/garden");
    fs::write(there.join("plan"), "secret").unwrap();
    assert_eq!(run().1["here"], false);
    assert!(!here.exists());
    project(&pair.sandbox, ds.path(), "garden");
    fs::write(here.join("plan"), "letter").unwrap();
    fs::write(here.join("ours"), "extra").unwrap();
    fs::write(there.join("theirs"), "another").unwrap();
    fs::create_dir(there.join("target")).unwrap();
    fs::write(there.join("target/ignored.txt"), "cache").unwrap();
    let (code, report) = run();
    assert_eq!(code, 200, "{report}");
    assert_eq!(report["same"], false);
    for (field, path) in [
        ("only_here", "garden/ours"),
        ("only_there", "garden/theirs"),
        ("different", "garden/plan"),
    ] {
        assert_eq!(report[field]["paths"], json!([path]), "{report}");
    }
    for secret in ["secret", "letter", "ignored.txt"] {
        assert!(!report.to_string().contains(secret));
    }
    pair.run(garden, id, &[]);
    assert!(
        printed(&pair.finished(id))
            .iter()
            .any(|(_, l)| l.contains("garden/plan"))
    );
    for direction in ["push", "pull"] {
        assert_ne!(
            api.transfer(json!({"project":"garden","direction":direction}))
                .0,
            200
        );
    }
    assert_eq!(fs::read_to_string(here.join("plan")).unwrap(), "letter");
    assert_eq!(fs::read_to_string(there.join("plan")).unwrap(), "secret");
    assert!(
        pair.host
            .state()
            .project(garden)
            .unwrap()
            .last_transfer
            .is_none()
    );
    fs::remove_file(here.join("ours")).unwrap();
    fs::remove_file(there.join("theirs")).unwrap();
    fs::write(here.join("plan"), "secret").unwrap();
    assert_eq!(run().1["same"], true);
    grant(vec![pair.sandbox_id], true);
    let listed = api.json("/v1/commands").1;
    assert_eq!(listed["commands"][0]["gated"], true, "{listed}");
    for allow in [false, true] {
        std::thread::scope(|scope| {
            let job = scope.spawn(run);
            wait(&pair.host, "approval", |s| !s.approvals.is_empty());
            let ask = pair.host.state().approvals[0].id;
            pair.host.act(Action::AnswerRun(ask, allow));
            assert_eq!(job.join().unwrap().0 == 200, allow);
        });
    }
    pair.sandbox.act(Action::SetControlTransfers(false));
    pair.sandbox.settle();
    assert_eq!(run().0, 403);
    assert_eq!(api.json("/v1/commands").1["commands"], json!([]));
    pair.sandbox.act(Action::SetControlTransfers(true));
    pair.sandbox.settle();
    grant(vec![], false);
    assert_ne!(run().0, 200);
}

#[test]
fn a_copy_that_cannot_be_compared_says_whose_it_is_and_what_to_change() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let mine = project(&pair.sandbox, ds.path(), "garden");
    let grant = FileGrant {
        computers: vec![pair.sandbox_id],
        ..Default::default()
    };
    pair.host.act(Action::ConfigureCompare(garden, grant));
    pair.host.settle();
    let id = pair.host.state().project(garden).unwrap().commands[0].id;
    let api = api(&pair.sandbox);
    let run = || api.run(json!({"command":id}));
    assert_eq!(run().1["same"], true);
    // Two folders whose names read the same, which adding a folder tells
    // apart for ASCII letters only. Paths are paired by folder name.
    let twins = |core: &project_transfer::core::AppCore, root: &std::path::Path, to| {
        for at in ["a/Äpfel", "b/äpfel"] {
            fs::create_dir_all(root.join(at)).unwrap();
            core.act(Action::AddFolder(to, root.join(at)));
        }
        core.settle();
    };
    twins(&pair.sandbox, ds.path(), mine);
    let (code, report) = run();
    assert_eq!(code, 502, "{report}");
    assert_eq!(
        report["error"],
        "This computer's copy has two folders whose names read the same. Give them distinct \
         names here, then compare again."
    );
    let extra = pair.sandbox.state().project(mine).unwrap().folders[2].id;
    pair.sandbox.act(Action::RemoveFolder(mine, extra));
    pair.sandbox.settle();
    twins(&pair.host, dh.path(), garden);
    let (code, report) = run();
    assert_eq!(code, 502, "{report}");
    let why = report["error"].as_str().unwrap();
    assert!(
        why.starts_with("The other computer's copy has two folders whose names read the same."),
        "{why}"
    );
    // The window's run says the same, and neither names a place.
    pair.run(garden, id, &[]);
    let ended = pair.finished(id);
    assert!(format!("{:?}", ended.status).contains(why), "{ended:?}");
    for place in [dh.path(), ds.path()] {
        assert!(!format!("{report} {ended:?}").contains(&*place.to_string_lossy()));
    }
    // The computer whose copy it was has the two that failed in its history.
    use project_transfer::{core::Outcome, model::groups::Row};
    let failed = |s: &project_transfer::core::UiState| {
        let asked = s.history.recent(garden, Row::Here(id));
        asked.filter(|r| r.outcome == Outcome::Failed).count()
    };
    wait(&pair.host, "the failed checks in the history", |s| {
        failed(s) == 2
    });
}

/// Windows doesn't read a file that another program opened for itself
/// alone, which an open document or database does there.
#[cfg(windows)]
#[test]
fn a_file_that_another_program_holds_open_is_named_only_on_its_own_computer() {
    use std::os::windows::fs::OpenOptionsExt;
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    project(&pair.sandbox, ds.path(), "garden");
    let grant = FileGrant {
        computers: vec![pair.sandbox_id],
        ..Default::default()
    };
    pair.host.act(Action::ConfigureCompare(garden, grant));
    pair.host.settle();
    let id = pair.host.state().project(garden).unwrap().commands[0].id;
    let api = api(&pair.sandbox);
    let run = || api.run(json!({"command":id}));
    for (root, whose) in [
        (ds.path(), "this computer's"),
        (dh.path(), "the other computer's"),
    ] {
        let file = root.join("src/garden/ledger");
        fs::write(&file, "rows").unwrap();
        let mut alone = fs::OpenOptions::new();
        let held = alone.read(true).share_mode(0).open(&file).unwrap();
        let (code, report) = run();
        assert_eq!(code, 502, "{report}");
        let why = report["error"].as_str().unwrap();
        let told = format!("A file in {whose} copy is open in another program");
        assert!(why.starts_with(&told), "{why}");
        // Which file to close is for the computer that has it.
        assert_eq!(
            why.contains("The file is `ledger`."),
            root == ds.path(),
            "{why}"
        );
        assert!(root == ds.path() || !why.contains("ledger"), "{why}");
        drop(held);
        fs::remove_file(&file).unwrap();
    }
    assert_eq!(run().1["same"], true);
}
