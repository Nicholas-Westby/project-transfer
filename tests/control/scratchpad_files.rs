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
    assert_eq!((code, &v["delivered"]), (200, &json!(true)), "{v}");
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

    // A change of its text keeps its files, and an empty list drops them
    // from the note, though not from what it held before.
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
    let one = format!("{PATH}/{}", note["id"].as_str().unwrap());
    let now = host.json(&one).1;
    assert_eq!(now["files"], json!([]));
    assert_eq!(now["earlier"][0]["files"], note["files"]);
    assert!(there.exists());
    let clear = json!({"action":"clear","id":note["id"]});
    assert_eq!(host.post(PATH, clear).0, 200);
    gone(there.parent().unwrap());
    assert!(plan.exists() && beds.exists());
}

#[test]
fn a_replacement_brings_its_own_files_and_the_ones_before_stay_with_theirs() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let from = tempfile::tempdir().unwrap();
    let plan = from.path().join("plan.txt");
    std::fs::write(&plan, "mint").unwrap();
    let pair = paired_cores(start_with_api(dh.path()), start_with_api(ds.path()));
    let (caller, host) = (api(&pair.sandbox), api(&pair.host));
    let ask = json!({"action":"send","computer":pair.host_id,"name":"Plan","files":[plan]});
    let id = caller.post(PATH, ask.clone()).1["id"].clone();
    std::fs::write(&plan, "basil").unwrap();
    let mut again = ask;
    again["replaces"] = id.clone();
    assert_eq!(caller.post(PATH, again).1["id"], id);
    let one = format!("{PATH}/{}", id.as_str().unwrap());
    let note = host.json(&one).1;
    let read = |v: &serde_json::Value| {
        std::fs::read_to_string(v["files"][0]["path"].as_str().unwrap()).unwrap()
    };
    assert_eq!(read(&note), "basil");
    assert_eq!(read(&note["earlier"][0]), "mint");
}

/// What it came with goes, and the notes that name it now keep it.
#[test]
fn a_file_that_came_stays_with_every_note_that_a_program_puts_it_in() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let from = tempfile::tempdir().unwrap();
    let (plan, beds) = (from.path().join("plan.txt"), from.path().join("beds"));
    std::fs::write(&plan, "mint").unwrap();
    std::fs::create_dir(&beds).unwrap();
    std::fs::write(beds.join("plot.txt"), "peas").unwrap();
    let pair = paired_cores(start_with_api(dh.path()), start_with_api(ds.path()));
    let (caller, host) = (api(&pair.sandbox), api(&pair.host));
    let send = |files: serde_json::Value, replaces: Option<&serde_json::Value>| {
        let mut ask = json!({"action":"send","computer":pair.host_id,"name":"Plan"});
        (ask["text"], ask["files"]) = (json!("See the plan."), files);
        if let Some(id) = replaces {
            ask["replaces"] = id.clone();
        }
        caller.post(PATH, ask).1["id"].clone()
    };
    let read = |id: &serde_json::Value| host.json(&format!("{PATH}/{}", id.as_str().unwrap())).1;
    let place = |v: &serde_json::Value| Path::new(v["path"].as_str().unwrap()).to_owned();

    let last = send(json!([plan]), None);
    let last = place(&read(&last)["files"][0]);
    let id = send(json!([plan, beds]), None);
    // The next version has none, so only the one before has them.
    assert_eq!(send(json!([]), Some(&id)), id);
    let before = read(&id)["earlier"][0]["files"].clone();
    let (plan, plot) = (place(&before[0]), place(&before[1]).join("plot.txt"));
    let again = json!({"action":"save","id":id,"name":"Plan","text":"Mine","files":[plan]});
    assert_eq!(host.post(PATH, again).0, 200);
    let part = json!({"action":"save","name":"Plot","files":[plot]});
    let part = host.post(PATH, part).1["id"].clone();

    pair.host.act(Action::Unpair(pair.sandbox_id));
    pair.host.settle();
    gone(&last);
    assert_eq!(read(&id)["earlier"], json!([]));
    for (id, text) in [(&id, "mint"), (&part, "peas")] {
        let at = place(&read(id)["files"][0]);
        assert_eq!(std::fs::read_to_string(at).unwrap(), text);
        assert_eq!(host.post(PATH, json!({"action":"clear","id":id})).0, 200);
    }
    gone(plan.parent().unwrap());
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
