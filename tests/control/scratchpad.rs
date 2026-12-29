use crate::{api_support::api, core_support::start_with_api, remote_support::paired_cores};
use project_transfer::core::Action;
use serde_json::json;

const PATH: &str = "/v1/scratchpad";

#[test]
fn notes_are_local_unless_sent_and_delivery_is_a_copy_even_for_the_same_name() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_cores(start_with_api(dh.path()), start_with_api(ds.path()));
    let caller = api(&pair.sandbox);
    let host = api(&pair.host);
    let list = || host.json(PATH).1["notes"].as_array().unwrap().clone();
    assert_eq!(caller.get(PATH, None).0, 401);
    let text = "  a private note\n\tthis is a second line\n";
    let (code, v) = caller.post(PATH, json!({"action":"save","name":"Draft","text":text}));
    assert_eq!(code, 200, "{v}");
    let id = &v["id"];
    assert_eq!(caller.json(PATH).1["notes"][0]["text"], text);
    let edit = json!({"action":"save","id":id,"name":"Review","text":text});
    assert_eq!(caller.post(PATH, edit.clone()).0, 200);
    assert_eq!(caller.json(PATH).1["notes"][0]["name"], "Review");
    assert!(list().is_empty());
    let copy = json!({"action":"send","computer":pair.host_id,"name":"Review","text":text});
    let mut ids = vec![];
    for _ in 0..2 {
        let (code, receipt) = caller.post(PATH, copy.clone());
        assert_eq!(code, 200, "{receipt}");
        ids.insert(0, receipt["id"].clone());
        assert_eq!(receipt, json!({"id":ids[0],"delivered":true}));
    }
    let entries = list();
    assert_eq!(entries.len(), 2);
    assert_ne!(entries[0]["id"], entries[1]["id"]);
    // Each is known by the id that the sender was told.
    assert_eq!([&entries[0]["id"], &entries[1]["id"]], [&ids[0], &ids[1]]);
    assert_eq!(entries[0]["from"], json!(pair.sandbox_id));
    assert_eq!(entries[0]["text"], text);
    assert_eq!(
        host.post(PATH, json!({"action":"clear","id":entries[0]["id"]}))
            .0,
        200
    );
    assert_eq!(list().len(), 1);
    assert_eq!(caller.post(PATH, json!({"action":"clear","id":id})).0, 200);
    assert_eq!(caller.post(PATH, edit).0, 404);
    assert_eq!(list().len(), 1);
    pair.host.act(Action::SetReceiveNotes(false));
    pair.host.settle();
    assert_eq!(caller.post(PATH, copy).0, 403);
    for core in [&pair.host, &pair.sandbox] {
        assert!(
            core.state()
                .activity
                .iter()
                .all(|l| !l.text.contains("private note") && !l.text.contains("Review"))
        );
    }
    pair.host.act(Action::Unpair(pair.sandbox_id));
    pair.host.settle();
    assert!(list().is_empty());
}

#[test]
fn reject_invalid_notes_and_unrecognized_or_remote_edits() {
    let home = tempfile::tempdir().unwrap();
    let app = start_with_api(home.path());
    let api = api(&app);
    for invalid in [
        json!({"action":"save","name":"  ","text":"hello"}),
        json!({"action":"save","name":"hidden\u{202e}","text":"hello"}),
        json!({"action":"save","name":"secret","text":"x".repeat(65537)}),
        json!({"action":"save","name":"name","text":"\0"}),
        json!({"action":"save","name":"name","text":"pay\u{200b}load"}),
        json!({"action":"save","name":"name","text":"one\rtwo"}),
        json!({"action":"save","name":"one\ntwo","text":"ok"}),
        json!({"action":"save","name":"name","text":"ok","sender":"fake"}),
        json!({"action":"clear","computer":"other","id":uuid::Uuid::new_v4()}),
        json!({"action":"send","name":"name","text":"ok"}),
        json!({"action":"clear"}),
    ] {
        assert_eq!(api.post(PATH, invalid).0, 400);
    }
    assert!(app.state().scratchpad.is_empty());
}

#[test]
fn a_note_is_kept_as_it_shows_and_an_edited_copy_is_no_longer_the_senders() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_cores(start_with_api(dh.path()), start_with_api(ds.path()));
    let (caller, host) = (api(&pair.sandbox), api(&pair.host));
    // The window shows a line end as one character and nothing for what
    // hides, so neither is kept: a copy holds what the note showed.
    let hidden =
        json!({"action":"send","computer":pair.host_id,"name":"Plan","text":"a\nb\u{202e}c"});
    let (code, why) = caller.post(PATH, hidden);
    assert_eq!(code, 400, "{why}");
    let said = why["error"].as_str().unwrap();
    assert!(said.starts_with("Line 2 of the note has a character that doesn't show, U+202E"));
    let sent =
        json!({"action":"send","computer":pair.host_id,"name":" ⚠️ Plan ","text":"one\r\ntwo ❤️"});
    assert_eq!(caller.post(PATH, sent).0, 200);
    let got = host.json(PATH).1["notes"][0].clone();
    assert_eq!(got["name"], "⚠️ Plan");
    assert_eq!(got["text"], "one\ntwo ❤️");
    assert_eq!(got["from"], json!(pair.sandbox_id));
    // Saved again as it is, it is still what the other computer sent.
    let same = json!({"action":"save","id":got["id"],"name":"⚠️ Plan","text":"one\r\ntwo ❤️"});
    assert_eq!(host.post(PATH, same).0, 200);
    assert_eq!(
        host.json(PATH).1["notes"][0]["from"],
        json!(pair.sandbox_id)
    );
    let edited = json!({"action":"save","id":got["id"],"name":"⚠️ Plan","text":"three"});
    assert_eq!(host.post(PATH, edited).0, 200);
    let now = host.json(PATH).1["notes"][0].clone();
    assert_eq!(now["text"], "three");
    assert!(now["from"].is_null() && now["sender"].is_null(), "{now}");
}
