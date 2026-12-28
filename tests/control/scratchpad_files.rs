//! Files and folders sent with a scratchpad note, from one app to another.

use crate::{api_support::api, core_support::start_with_api, remote_support::paired_cores};
use project_transfer::core::Action;
use serde_json::json;
use std::path::Path;
use std::time::{Duration, Instant};

const PATH: &str = "/v1/scratchpad";

fn gone(path: &Path) {
    let by = Instant::now() + Duration::from_secs(10);
    while path.exists() {
        assert!(Instant::now() < by, "{} is still there", path.display());
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn files_and_folders_arrive_whole_and_go_with_their_note() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let from = tempfile::tempdir().unwrap();
    // More than one piece on its way, and a file with nothing in it.
    let large: Vec<u8> = (0..3_000_000u32).map(|n| (n % 251) as u8).collect();
    let beds = from.path().join("Süd beds");
    std::fs::create_dir_all(beds.join("deep/empty")).unwrap();
    std::fs::write(beds.join("deep/plot.bin"), &large).unwrap();
    std::fs::write(beds.join(".hidden"), "").unwrap();
    let plan = from.path().join("plan.txt");
    std::fs::write(&plan, "mint").unwrap();

    let pair = paired_cores(start_with_api(dh.path()), start_with_api(ds.path()));
    let (caller, host) = (api(&pair.sandbox), api(&pair.host));
    let ask = json!({"action":"send","computer":pair.host_id,"files":[beds, plan]});
    let (code, v) = caller.post(PATH, ask);
    assert_eq!((code, &v), (200, &json!({"delivered":true})));
    assert_eq!(
        caller.json(PATH).1["notes"],
        json!([]),
        "sending keeps no note"
    );

    let note = host.json(PATH).1["notes"][0].clone();
    assert_eq!(note["name"], "Süd beds", "{note}");
    assert_eq!(note["from"], json!(pair.sandbox_id));
    let files = note["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(
        (&files[0]["folder"], &files[0]["files"]),
        (&json!(true), &json!(2))
    );
    assert_eq!(files[0]["bytes"], large.len());
    let there = Path::new(files[0]["path"].as_str().unwrap()).to_owned();
    assert!(there.starts_with(dh.path()));
    assert_eq!(std::fs::read(there.join("deep/plot.bin")).unwrap(), large);
    assert!(there.join("deep/empty").is_dir() && there.join(".hidden").is_file());
    let time = |p: &Path| std::fs::metadata(p).unwrap().modified().unwrap();
    let ms = |p: &Path| {
        time(p)
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    };
    let copy = there.parent().unwrap().join("plan.txt");
    assert_eq!(ms(&copy), ms(&plan));

    // A change of its text keeps its files, and an empty list drops them.
    let edit = json!({"action":"save","id":note["id"],"name":"Beds","text":"seen"});
    assert_eq!(host.post(PATH, edit).0, 200);
    // So does one of its name alone, which keeps the text as well.
    let named = json!({"action":"save","id":note["id"],"name":"Plots"});
    assert_eq!(host.post(PATH, named).0, 200);
    let now = host.json(PATH).1["notes"][0].clone();
    assert_eq!(
        (&now["name"], &now["text"]),
        (&json!("Plots"), &json!("seen"))
    );
    assert_eq!(
        (&now["files"], &now["from"]),
        (&note["files"], &json!(null))
    );
    let drop = json!({"action":"save","id":note["id"],"name":"Beds","text":"seen","files":[]});
    assert_eq!(host.post(PATH, drop).0, 200);
    gone(there.parent().unwrap());
    assert!(plan.exists() && beds.exists());
}

#[test]
fn unpairing_and_turned_off_delivery_leave_no_files() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let from = tempfile::tempdir().unwrap();
    let plan = from.path().join("plan.txt");
    std::fs::write(&plan, "mint").unwrap();
    let pair = paired_cores(start_with_api(dh.path()), start_with_api(ds.path()));
    let (caller, host) = (api(&pair.sandbox), api(&pair.host));
    let ask = json!({"action":"send","computer":pair.host_id,"files":[plan]});
    assert_eq!(caller.post(PATH, ask.clone()).0, 200);
    let note = host.json(PATH).1["notes"][0].clone();
    let at = Path::new(note["files"][0]["path"].as_str().unwrap()).to_owned();
    assert!(at.is_file());
    pair.host.act(Action::SetReceiveNotes(false));
    pair.host.settle();
    assert_eq!(caller.post(PATH, ask.clone()).0, 403);
    assert_eq!(
        std::fs::read_dir(at.parent().unwrap().parent().unwrap())
            .unwrap()
            .count(),
        1
    );
    pair.host.act(Action::Unpair(pair.sandbox_id));
    pair.host.settle();
    gone(&at);
}

#[test]
fn what_cannot_be_sent_is_named() {
    let home = tempfile::tempdir().unwrap();
    let app = start_with_api(home.path());
    let api = api(&app);
    let missing = home.path().join("nowhere.txt");
    for files in [json!(["plan.txt"]), json!([missing])] {
        let (code, v) = api.post(PATH, json!({"action":"save","name":"x","files":files}));
        assert_eq!(code, 400, "{v}");
        let named = files[0].as_str().unwrap();
        assert!(v["error"].as_str().unwrap().contains(named), "{v}");
    }
    // Neither a text nor a file is still no note.
    let empty = json!({"action":"save","name":"x","files":[]});
    assert_eq!(api.post(PATH, empty).0, 400);
}

#[test]
fn a_program_hears_that_a_note_is_cleared_once_its_files_are_gone() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let from = tempfile::tempdir().unwrap();
    for n in 0..200 {
        std::fs::write(from.path().join(format!("{n}.txt")), "mint").unwrap();
    }
    let pair = paired_cores(start_with_api(dh.path()), start_with_api(ds.path()));
    let (caller, host) = (api(&pair.sandbox), api(&pair.host));
    let ask = json!({"action":"send","computer":pair.host_id,"files":[from.path()]});
    assert_eq!(caller.post(PATH, ask).0, 200);
    let note = host.json(PATH).1["notes"][0].clone();
    let there = Path::new(note["files"][0]["path"].as_str().unwrap()).to_owned();
    assert!(there.exists());
    let answer = host.post(PATH, json!({"action":"clear","id":note["id"]}));
    assert_eq!(answer, (200, json!({"cleared":true})));
    assert!(!there.parent().unwrap().exists());
}
