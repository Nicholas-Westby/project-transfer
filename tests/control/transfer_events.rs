use crate::api_support::{Api, api};
use crate::core_support::{ALL, start_with_api, wait};
use crate::remote_support::{paired_cores, project};
use project_transfer::core::{Action, OnNow};
use project_transfer::model::Direction;
use project_transfer::remote_commands::{Continuous, Stops};
use serde_json::{Value, json};
use std::io::Write;

const PATH: &str = "/v1/transfer-events";

#[test]
fn both_ends_see_a_transfer_and_subsequent_continuous_passes() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_cores(start_with_api(dh.path()), start_with_api(ds.path()));
    let here = api(&pair.sandbox);
    let there = api(&pair.host);
    let id = project(&pair.sandbox, ds.path(), "site");
    let source = ds.path().join("src/site/home.txt");
    std::fs::write(&source, "first").unwrap();
    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    pair.host.settle();
    let mut cursors = [&here, &there].map(|api| {
        let (status, answer) = api.post(PATH, json!({}));
        assert_eq!(status, 200, "{answer}");
        assert_eq!(answer["events"], json!([]));
        answer["cursor"].clone()
    });
    assert_eq!(here.post(PATH, json!({"timeout_seconds":26})).0, 400);
    assert_eq!(here.post(PATH, json!({"flow":"nonsense"})).0, 400);
    let (code, push) = here.transfer(json!({"direction":"push","project":id}));
    assert_eq!(code, 200, "{push}");
    let mut check = |continuous, incoming| {
        for (i, api) in [&here, &there].iter().enumerate() {
            let flow = if incoming == (i == 0) {
                "incoming"
            } else {
                "outgoing"
            };
            let body = json!({"after":cursors[i],"flow":flow,"project_id":id,"timeout_seconds":0});
            let (status, answer) = api.post(PATH, body.clone());
            assert_eq!(status, 200, "{answer}");
            assert_eq!(answer["missed"], false);
            let events = answer["events"].as_array().unwrap();
            assert_eq!(events.len(), 2, "{answer}");
            assert_eq!(events[0]["state"], "started");
            assert_eq!(events[0]["transfer_id"], events[1]["transfer_id"]);
            let e = &events[1];
            assert_eq!(e["state"], "completed");
            assert_eq!(e["by_peer"], i == 1);
            assert_eq!(e["continuous"], continuous);
            assert_eq!(e["files"], 1);
            assert_eq!(e["removed"], 0);
            assert_eq!(e["failed"], 0);
            assert_eq!(api.post(PATH, body).1, answer);
            cursors[i] = answer["cursor"].clone();
        }
    };
    check(false, false);
    let copy = pair.host.state().project(id).unwrap().folders[0]
        .local_path
        .clone()
        .unwrap();
    std::fs::write(copy.join("home.txt"), "pulled back").unwrap();
    let (code, pull) = here.transfer(json!({"direction":"pull","project":id}));
    assert_eq!(code, 200, "{pull}");
    check(false, true);

    let set = Continuous {
        direction: Direction::Push,
        with: Some(pair.host_id),
        stops: Stops::IdleHour,
    };
    pair.sandbox
        .act(Action::ContinuousCommand(id, None, set, String::new()));
    pair.sandbox.settle();
    let cmd = pair
        .sandbox
        .state()
        .project(id)
        .unwrap()
        .commands
        .last()
        .unwrap()
        .id;
    pair.sandbox.act(Action::RunContinuous(id, cmd));
    wait(&pair.sandbox, "first check", |s| {
        s.ongoing(cmd).is_some_and(|o| o.now == OnNow::Waiting)
    });
    for (n, text) in ["second version", "third"].iter().enumerate() {
        std::fs::write(&source, text).unwrap();
        wait(&pair.sandbox, "a pass", |s| {
            s.ongoing(cmd)
                .is_some_and(|o| o.files > n as u64 && o.now == OnNow::Waiting)
        });
        check(true, false);
    }
    // A folder counts once on both computers, whatever went with it.
    let gone = source.with_file_name("old");
    std::fs::create_dir(&gone).unwrap();
    for n in 0..3 {
        std::fs::write(gone.join(format!("{n}.txt")), "x").unwrap();
        std::fs::write(source.with_file_name(format!("keep-{n}.txt")), "x").unwrap();
    }
    wait(&pair.sandbox, "the folder to go there", |s| {
        s.ongoing(cmd)
            .is_some_and(|o| o.files >= 8 && o.now == OnNow::Waiting)
    });
    let last = |api: &Api| api.post(PATH, json!({})).1["cursor"].clone();
    let before = [last(&here), last(&there)];
    std::fs::remove_dir_all(&gone).unwrap();
    wait(&pair.host, "the folder to go", |_| {
        !copy.join("old").exists()
    });
    for (api, after) in [&here, &there].iter().zip(&before) {
        let body = json!({"after": after, "project": "site", "timeout_seconds": 20});
        let mut events = Vec::new();
        let mut from = body.clone();
        while events.len() < 2 {
            let (status, answer) = api.post(PATH, from.clone());
            assert_eq!(
                (status, &answer["missed"]),
                (200, &json!(false)),
                "{answer}"
            );
            events.extend(answer["events"].as_array().unwrap().clone());
            from["after"] = answer["cursor"].clone();
        }
        assert_eq!(
            (&events[1]["files"], &events[1]["removed"]),
            (&json!(0), &json!(1))
        );
    }
    pair.sandbox.act(Action::StopCommand(cmd));
    pair.sandbox.act(Action::SetControlTransfers(false));
    pair.sandbox.settle();
    assert_eq!(here.post(PATH, json!({})).0, 403);
}

/// A program picks out a computer and a project by name as it does
/// everywhere, and by their ids too, which the events give.
#[test]
fn events_are_picked_by_name_or_id() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_cores(start_with_api(dh.path()), start_with_api(ds.path()));
    let here = api(&pair.sandbox);
    let id = project(&pair.sandbox, ds.path(), "site");
    pair.host.act(Action::SetAllows(pair.sandbox_id, ALL));
    pair.host.settle();
    let after = here.post(PATH, json!({})).1["cursor"].clone();
    let (code, push) = here.transfer(json!({"direction":"push","project":id}));
    assert_eq!(code, 200, "{push}");
    let host = pair
        .sandbox
        .state()
        .peer(pair.host_id)
        .unwrap()
        .peer
        .name
        .clone();
    let asked = |key: &str, value: Value| {
        let body = json!({"after": after, "timeout_seconds": 0, key: value});
        let (status, answer) = here.post(PATH, body);
        (status, answer["events"].as_array().map_or(0, Vec::len))
    };
    for (key, value) in [
        ("project", json!("SITE")),
        ("project", json!(id)),
        ("project_id", json!(id)),
        ("computer", json!(host)),
        ("computer_id", json!(pair.host_id)),
    ] {
        assert_eq!(asked(key, value), (200, 2), "{key}");
    }
    // A project that comes with its first transfer isn't here yet.
    assert_eq!(asked("project", json!(uuid::Uuid::new_v4())), (200, 0));
    assert_eq!(asked("project", json!("orchard")).0, 404);
    assert_eq!(asked("computer", json!("Nobody")).0, 404);
}

/// 64 requests have a place here at once, and a program that was ended
/// while it waited would hold one for all of its time.
#[test]
fn a_program_that_left_gives_its_place_back() {
    let dir = tempfile::tempdir().unwrap();
    let core = start_with_api(dir.path());
    let api = api(&core);
    let after = api.post(PATH, json!({})).1["cursor"].clone();
    let body = json!({"after": after, "timeout_seconds": 25}).to_string();
    let host = api.url.strip_prefix("http://").unwrap();
    for _ in 0..64 {
        let mut stream = std::net::TcpStream::connect(host).unwrap();
        let ask = format!(
            "POST {PATH} HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            api.token,
            body.len()
        );
        stream.write_all(ask.as_bytes()).unwrap();
    }
    let began = std::time::Instant::now();
    assert_eq!(api.get("/v1/help?brief", None).0, 200);
    assert!(began.elapsed().as_secs() < 10, "{:?}", began.elapsed());
}
