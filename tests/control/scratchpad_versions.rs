//! A program that writes a note anew, here or on a paired computer, and
//! what the note held before.
use crate::{api_support::api, core_support::start_with_api, remote_support::paired_cores};
use project_transfer::core::Action;
use serde_json::{Value, json};

const PATH: &str = "/v1/scratchpad";

fn texts(all: &Value) -> Vec<&str> {
    let all = all.as_array().unwrap().iter();
    all.map(|v| v["text"].as_str().unwrap()).collect()
}

#[test]
fn a_note_keeps_what_it_held_before_each_save() {
    let home = tempfile::tempdir().unwrap();
    let app = start_with_api(home.path());
    let api = api(&app);
    let save = |more: Value| {
        let mut body = json!({"action":"save","name":"Plan"});
        let fields = more.as_object().unwrap().clone();
        body.as_object_mut().unwrap().extend(fields);
        api.post(PATH, body)
    };
    let (code, first) = save(json!({"text":"Mint"}));
    assert_eq!((code, &first["version"]), (200, &json!(1)));
    let id = &first["id"];
    let one = format!("{PATH}/{}", id.as_str().unwrap());
    assert_eq!(save(json!({"id":id,"text":"Basil"})).1["version"], 2);
    // The same again is no change.
    assert_eq!(save(json!({"id":id,"text":"Basil"})).1["version"], 2);
    // A program that read version 1 hasn't seen what is there now.
    let (code, why) = save(json!({"id":id,"version":1,"text":"Peas"}));
    assert_eq!(code, 409, "{why}");
    assert!(
        why["error"].as_str().unwrap().contains("version 2"),
        "{why}"
    );
    assert_eq!(save(json!({"id":id,"version":2,"text":"Peas"})).0, 200);
    assert_eq!(save(json!({"version":2,"text":"Peas"})).0, 400);

    let note = api.json(&one).1;
    assert_eq!(
        (&note["text"], &note["version"]),
        (&json!("Peas"), &json!(3))
    );
    assert_eq!(
        (&note["by"], &note["from"]),
        (&json!("program"), &json!(null))
    );
    assert_eq!(texts(&note["earlier"]), ["Mint", "Basil"]);
    // The list has the newest alone, or it would take megabytes.
    let list = api.json(PATH).1;
    assert_eq!(texts(&list["notes"]), ["Peas"]);
    assert!(list["notes"][0].get("earlier").is_none());
    assert_eq!(api.post(&one, json!({"action":"clear","id":id})).0, 405);
    assert_eq!(api.get(&one, None).0, 401);
    assert_eq!(api.post(PATH, json!({"action":"clear","id":id})).0, 200);
    assert_eq!(api.json(&one).0, 404);
    assert_eq!(api.json(&format!("{PATH}/plan")).0, 404);
    // Gone, whether or not what it would keep of the note is needed.
    for more in [json!({"id":id}), json!({"id":id,"text":"Peas"})] {
        let (code, why) = save(more);
        assert_eq!(code, 404, "{why}");
    }
}

#[test]
fn a_program_replaces_the_note_it_sent_to_another_computer() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_cores(start_with_api(dh.path()), start_with_api(ds.path()));
    let (caller, host) = (api(&pair.sandbox), api(&pair.host));
    let send = |text: &str, replaces: Option<&Value>| {
        let mut body = json!({"action":"send","computer":pair.host_id,"name":"Report","text":text});
        if let Some(id) = replaces {
            body["replaces"] = id.clone();
        }
        caller.post(PATH, body)
    };
    let id = send("Two beds are dry.", None).1["id"].clone();
    let one = format!("{PATH}/{}", id.as_str().unwrap());
    let (code, said) = send("One bed is dry.", Some(&id));
    assert_eq!((code, said), (200, json!({"id":id,"delivered":true})));
    let note = host.json(&one).1;
    assert_eq!(note["text"], "One bed is dry.");
    assert_eq!(note["from"], json!(pair.sandbox_id));
    assert_eq!(texts(&note["earlier"]), ["Two beds are dry."]);
    // Someone at the other computer edits it. The next one replaces that,
    // and it stays among the versions.
    let edit = json!({"action":"save","id":id,"name":"Report","text":"I watered it."});
    assert_eq!(host.post(PATH, edit).0, 200);
    assert_eq!(send("All beds are fine.", Some(&id)).0, 200);
    let note = host.json(&one).1;
    assert_eq!(note["version"], 4);
    assert_eq!(texts(&note["earlier"])[2], "I watered it.");
    assert_eq!(host.json(PATH).1["notes"].as_array().unwrap().len(), 1);

    // A program that lost the id finds it in the list, and one that the
    // window sent isn't there.
    let sent = caller.json(PATH).1["sent"].clone();
    assert_eq!(sent.as_array().unwrap().len(), 1, "{sent}");
    assert_eq!((&sent[0]["id"], &sent[0]["name"]), (&id, &json!("Report")));
    assert_eq!(sent[0]["computer_id"], json!(pair.host_id));

    // It replaces only what it sent, and learns nothing of any other note.
    let own = json!({"action":"save","name":"Own","text":"Shopping"});
    let own = host.post(PATH, own).1["id"].clone();
    let (code, why) = send("Peas", Some(&own));
    assert_eq!(code, 404, "{why}");
    let nowhere = send("Peas", Some(&json!(uuid::Uuid::new_v4())));
    assert_eq!(nowhere, (code, why));
    assert_eq!(host.post(PATH, json!({"action":"clear","id":id})).0, 200);
    assert_eq!(send("Peas", Some(&id)).0, 404);
    assert_eq!(caller.json(PATH).1["sent"], json!([]));

    pair.host.act(Action::SetReceiveNotes(false));
    pair.host.settle();
    assert_eq!(send("Peas", Some(&own)).0, 403);
}
