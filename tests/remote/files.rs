//! Files for a command's inputs, end to end: the sandbox sends copies of
//! its files with a run, from its window or from a program, the host keeps
//! them in a folder of the run's own while the command runs, and removes
//! them once it ends.

use crate::api_support::api;
use crate::core_support::{wait, wait_soon};
use crate::remote_support::*;
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, Kept, RunStatus};
use project_transfer::input_types::{InputType, TypedInput};
use project_transfer::run_files::Look;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn typed(var: &str, id: &str) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    }
}

/// Uses its files as one that opens a pull request might: the text of the
/// body, and the screenshots by name.
fn pull_request() -> CommandText {
    #[cfg(unix)]
    let line = "cat \"$INPUT_BODY\"; ls \"$INPUT_SHOTS\"; echo \"at $INPUT_SHOTS\"";
    // PowerShell, where the app lets `$INPUT_BODY` stand for the variable
    // and a variable is one argument, spaces and all.
    #[cfg(windows)]
    let line = "Get-Content -LiteralPath $INPUT_BODY; \
                Get-ChildItem -LiteralPath $INPUT_SHOTS -Name | Sort-Object; \"at $INPUT_SHOTS\"";
    CommandText::new("Open a pull request", line).typed(vec![
        typed("INPUT_BODY", "file"),
        typed("INPUT_SHOTS", "files"),
    ])
}

/// A pull request's body and two screenshots, on the sandbox.
fn prepared(ds: &Path) -> (PathBuf, Vec<PathBuf>) {
    let work = ds.join("work");
    std::fs::create_dir_all(work.join("shots")).unwrap();
    let body = work.join("pr.md");
    std::fs::write(&body, "# Fix the login page\n").unwrap();
    let shots = ["login.png", "home.png"].map(|n| {
        let shot = work.join("shots").join(n);
        std::fs::write(&shot, vec![7u8; 300_000]).unwrap();
        shot
    });
    (body, shots.to_vec())
}

/// Waits for `path` to be gone, as it is once the run's end is handled.
fn gone(path: &Path) {
    let end = Instant::now() + Duration::from_secs(60);
    while path.exists() {
        assert!(Instant::now() < end, "{} is still there", path.display());
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn a_run_gets_copies_of_the_askers_files_which_go_when_it_ends() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let pr = pair.offered_with(garden, pull_request());
    let (body, shots) = prepared(ds.path());

    pair.run_with_files(
        garden,
        pr,
        &[("INPUT_BODY", ""), ("INPUT_SHOTS", "")],
        vec![
            ("INPUT_BODY".into(), vec![body.clone()]),
            ("INPUT_SHOTS".into(), shots.clone()),
        ],
    );
    let run = pair.finished(pr);
    assert_eq!(run.status, RunStatus::Exited(Some(0)), "{:?}", run.lines);
    let out = printed(&run);
    assert_eq!(
        out[..3],
        [
            (false, "# Fix the login page"),
            (false, "home.png"),
            (false, "login.png"),
        ]
    );
    // In the host's data home, never where the sandbox had them.
    let at = PathBuf::from(out[3].1.strip_prefix("at ").unwrap());
    assert!(
        at.starts_with(dh.path().join("home").join("run-files")),
        "{at:?}"
    );
    gone(&at);
    use project_transfer::model::groups::Row;
    for (history, row) in [
        (pair.host.state().history.clone(), Row::Here(pr)),
        (
            pair.sandbox.state().history.clone(),
            Row::There(pair.host_id, pr),
        ),
    ] {
        let past = history.recent(garden, row).next().unwrap();
        assert!(past.parameters.is_empty(), "{:?}", past.parameters);
        assert_eq!(past.files.len(), 3);
        for path in shots.iter().chain([&body]) {
            let name = path.file_name().unwrap().to_string_lossy();
            assert!(past.files.iter().any(|f| f.name == name));
        }
    }
    // What each computer keeps of them doesn't go with the copies.
    for (core, row) in [
        (&pair.host, Row::Here(pr)),
        (&pair.sandbox, Row::There(pair.host_id, pr)),
    ] {
        wait(core, "a preview of the text", |s| {
            let past = s.history.recent(garden, row).next().unwrap();
            let body = past.files.iter().find(|f| f.name == "pr.md").unwrap();
            let Kept::Preview(shown) = body.kept() else {
                return false;
            };
            matches!(&shown.look, Look::Text(e) if e.text == "# Fix the login page")
        });
    }
    // How many and how much, and none of their names.
    wait(&pair.host, "the host to say what came", |s| {
        s.activity.iter().any(|l| {
            l.text
                .contains("ran `Open a pull request` in `garden` with 3 files (600.0 KB)")
        })
    });
    let told = pair.host.state().activity.clone();
    assert!(
        told.iter().all(|l| !l.text.contains("login.png")),
        "{told:#?}"
    );
    // Said as they began to come, too.
    let sending = "is sending 3 files (600.0 KB) for `Open a pull request` in `garden`.";
    assert!(told.iter().any(|l| l.text.ends_with(sending)), "{told:#?}");
    // The sandbox's own files are as they were.
    assert_eq!(
        std::fs::read_to_string(&body).unwrap(),
        "# Fix the login page\n"
    );
}

#[test]
fn a_run_stopped_while_its_files_travel_never_starts_and_leaves_nothing() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let pr = pair.offered_with(garden, pull_request());
    let (body, _) = prepared(ds.path());
    // Sparse: cheap to make here, and long enough on its way to be stopped.
    let video = ds.path().join("work").join("demo.mov");
    let file = std::fs::File::create(&video).unwrap();
    file.set_len(300_000_000).unwrap();

    pair.run_with_files(
        garden,
        pr,
        &[],
        vec![
            ("INPUT_BODY".into(), vec![body]),
            ("INPUT_SHOTS".into(), vec![video]),
        ],
    );
    let key = (pair.host_id, garden, pr);
    wait(&pair.sandbox, "the files to be on their way", |s| {
        s.remote_runs.get(&key).is_some_and(|r| r.sending.is_some())
    });
    pair.sandbox
        .act(Action::StopRemote(pair.host_id, garden, pr));
    assert_eq!(pair.finished(pr).status, RunStatus::Exited(None));
    let kept = dh.path().join("home").join("run-files");
    let empty = || kept.read_dir().map_or(true, |mut d| d.next().is_none());
    // Before the host gives up by itself on files that stop coming.
    let end = Instant::now() + Duration::from_secs(20);
    while !empty() {
        assert!(Instant::now() < end, "the host kept what came");
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(!said(&pair.host, "ran `Open a pull request`"));
    // Its user, told the files were coming, hears that they didn't.
    wait_soon(&pair.host, "the host to say the files didn't come", |s| {
        s.activity
            .iter()
            .any(|l| l.text.contains("its files for a run didn't all arrive"))
    });
}

#[test]
fn what_is_wrong_with_the_files_is_said_before_any_of_them_travel() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let pr = pair.offered_with(garden, pull_request());
    let (_, shots) = prepared(ds.path());
    let missing = ds.path().join("work").join("gone.md");
    let folder = ds.path().join("work").join("shots");

    pair.run_with_files(
        garden,
        pr,
        &[("INPUT_BODY", ""), ("INPUT_SHOTS", "")],
        vec![
            ("INPUT_BODY".into(), vec![missing.clone()]),
            ("INPUT_SHOTS".into(), vec![shots[0].clone(), folder.clone()]),
        ],
    );
    let want = format!(
        "`Open a pull request` did not run. INPUT_BODY: There is no file at `{}`. \
         INPUT_SHOTS: `{}` is a folder. Give the full path of each file in it instead.",
        missing.display(),
        folder.display()
    );
    wait(&pair.sandbox, "the problems", |s| {
        s.activity.iter().any(|l| l.text == want)
    });
    // Nothing reached the host.
    assert!(!dh.path().join("home").join("run-files").exists());
}

#[test]
fn a_program_sends_files_by_their_paths_and_hears_what_went() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    pair.offered_with(garden, pull_request());
    let (body, shots) = prepared(ds.path());
    let api = api(&pair.sandbox);

    let (status, list) = api.json("/v1/commands");
    assert_eq!(status, 200);
    let inputs = &list["commands"][0]["inputs"];
    assert_eq!(inputs[0]["type"], "file");
    assert_eq!(inputs[0]["max_files"], 1);
    assert_eq!(inputs[1]["type"], "files");
    assert_eq!(inputs[1]["max_files"], 100);
    assert_eq!(inputs[1]["max_bytes"], 1_000_000_000u64);

    let (status, ran) = api.run(json!({
        "command": "Open a pull request",
        "inputs": { "body": body, "shots": shots },
    }));
    assert_eq!(status, 200, "{ran}");
    assert_eq!(ran["exit_code"], 0);
    assert!(
        ran["stdout"]
            .as_str()
            .unwrap()
            .starts_with("# Fix the login page\nhome.png\nlogin.png\nat "),
        "{ran}"
    );
    assert_eq!(
        ran["sent"],
        json!([
            { "input": "INPUT_BODY", "name": "pr.md", "bytes": 21 },
            { "input": "INPUT_SHOTS", "name": "login.png", "bytes": 300_000 },
            { "input": "INPUT_SHOTS", "name": "home.png", "bytes": 300_000 },
        ])
    );

    // None at all for an input that takes any number.
    let (status, ran) = api.run(json!({
        "command": "Open a pull request",
        "inputs": { "body": body, "shots": [] },
    }));
    assert_eq!(status, 200, "{ran}");
    assert_eq!(
        ran["sent"],
        json!([{ "input": "INPUT_BODY", "name": "pr.md", "bytes": 21 }])
    );

    // Every problem at once, each with its input.
    let (status, refused) = api.run(json!({
        "command": "Open a pull request",
        "inputs": { "body": "pr.md", "shots": [shots[0], shots[0]] },
    }));
    assert_eq!(status, 400, "{refused}");
    assert_eq!(
        refused["problems"],
        json!([
            {
                "input": "INPUT_BODY",
                "problem": "`pr.md` isn't a full path on this computer. Give it from the top of \
                            the disk.",
            },
            {
                "input": "INPUT_SHOTS",
                "problem": format!(
                    "`{}` is given more than once. Give each file once.",
                    shots[0].display()
                ),
            },
        ])
    );
    let (status, refused) = api.run(json!({
        "command": "Open a pull request",
        "inputs": { "body": body, "shots": 3 },
    }));
    assert_eq!(status, 400);
    assert_eq!(
        refused["error"],
        "The value for INPUT_SHOTS must be a list of full paths of files on this computer, or \
         [] for none."
    );
    let (status, refused) = api.run(json!({
        "command": "Open a pull request",
        "inputs": { "shots": [] },
    }));
    assert_eq!(status, 400);
    assert_eq!(
        refused["error"],
        "`Open a pull request` needs a file: give its full path on this computer, as \
         INPUT_BODY under \"inputs\"."
    );
}
