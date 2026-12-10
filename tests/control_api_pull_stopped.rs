//! What the answer to a program's pull tells when the pull was stopped
//! part-way: how far it came isn't known, so it names all it had set out
//! to take from this computer, and what it may have done to the project.

mod api_support;
mod core_support;
mod pull_support;
mod remote_support;

use api_support::{Api, api};
use project_transfer::core::Action;
use pull_support::*;
use remote_support::*;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How many files the host changes before a pull that is to be stopped.
const MANY: usize = 800;

fn many(theirs: &Path, text: &str) {
    for n in 0..MANY {
        write(theirs.join(format!("many/{}/{n}.txt", n % 40)), text);
    }
}

fn ask(api: &Api) -> (u16, Value) {
    api.run(json!({ "command": "Pull files", "timeout_seconds": 600 }))
}

/// Garden with enough files for a pull to be stopped part-way, pulled
/// once: where it is on the host and here.
fn pulled_once(pair: &Pair, dh: &Path, api: &Api) -> (PathBuf, PathBuf) {
    let (_, theirs) = garden(pair, dh);
    write(theirs.join("aaa.txt"), "the host's");
    many(&theirs, "x");
    let (status, answer) = ask(api);
    assert_eq!((status, &answer["exit_code"]), (200, &json!(0)), "{answer}");
    (theirs, pulled_to(&answer))
}

/// The answer to a pull that the window cancelled once its first file
/// was written. `scene` sets up what the pull is to find. A pull that
/// got through before the cancel says nothing of a stop, so the scene is
/// set again, with the host's files changed anew.
fn stopped_part_way(
    pair: &Pair,
    api: &Api,
    places: (&Path, &Path),
    scene: impl Fn(usize),
) -> Value {
    let (theirs, mine) = places;
    for round in 1..=4 {
        scene(round);
        write(mine.join("aaa.txt"), "edited here, the only copy");
        many(theirs, &"changed ".repeat(round));
        let (status, answer) = std::thread::scope(|scope| {
            let run = scope.spawn(|| ask(api));
            let end = Instant::now() + Duration::from_secs(60);
            while read(mine.join("aaa.txt")) != "the host's" && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(1));
            }
            pair.sandbox.act(Action::CancelTransfer);
            run.join().unwrap()
        });
        assert_eq!(status, 200, "{answer}");
        if answer["exit_code"] == Value::Null {
            return answer;
        }
    }
    panic!(
        "The pull ended before it could be cancelled, four times over: this machine is too \
         fast for {MANY} changed files. Raise MANY."
    );
}

/// What it took is kept nowhere: the answer names all it had set out to
/// take from here.
#[test]
fn a_pull_stopped_part_way_names_what_it_set_out_to_take() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    let (theirs, mine) = pulled_once(&pair, dh.path(), &api);
    let answer = stopped_part_way(&pair, &api, (&theirs, &mine), |_| {
        write(mine.join("made-here.txt"), "the only copy too");
    });
    assert_eq!(read(mine.join("aaa.txt")), "the host's");
    let host = host_name(&pair);
    says(
        &answer,
        &[
            format!(
                "It had set out to remove these from this computer, as {host} doesn't have \
                 them, and may have removed some:\n  garden/made-here.txt\n"
            ),
            format!(
                "It had set out to replace or remove these, with no record that {host} ever \
                 had this computer's copy, and may have:\n"
            ),
            "  garden/aaa.txt: to be replaced\n".into(),
            "  garden/made-here.txt: to be removed\n".into(),
        ],
    );
    let why = answer["error"].as_str().unwrap();
    assert!(
        why.ends_with(
            " What it copied, replaced or removed by then stays that way, and each file is \
             whole. Ask again to pull the rest."
        ),
        "{why}"
    );
    assert!(answer["pulled"].get("only_here").is_none(), "{answer}");
    assert!(!out_of(&answer).contains("Note:"), "{answer}");
}

/// A pull takes the host's description before its first file. Stopped
/// after that, its answer is the only one that can say so: the next pull
/// finds the description as the host has it.
#[test]
fn a_pull_stopped_part_way_says_what_it_may_have_done_to_the_project() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    let (theirs, mine) = pulled_once(&pair, dh.path(), &api);
    let id = pair.host.state().projects[0].id;
    let describe = |core: &project_transfer::core::AppCore, text: String| {
        core.act(Action::SetDescription(id, text));
        core.settle();
        // The later edit is the one a pull keeps.
        std::thread::sleep(Duration::from_millis(30));
    };
    let answer = stopped_part_way(&pair, &api, (&theirs, &mine), |round| {
        describe(&pair.sandbox, format!("written on this computer, {round}"));
        describe(&pair.host, format!("the host's words, {round}"));
    });
    let described = pair
        .sandbox
        .state()
        .project(id)
        .unwrap()
        .description
        .clone();
    assert!(
        described.text.starts_with("the host's words"),
        "{described:?}"
    );
    let host = host_name(&pair);
    let note =
        format!("Note: `garden` on this computer may have the description from {host} now.\n");
    says(&answer, &[note]);
    // The pull after it has nothing of the kind to tell.
    let (_, answer) = ask(&api);
    assert_eq!(answer["exit_code"], 0, "{answer}");
    assert!(!out_of(&answer).contains("Note:"), "{answer}");
}
