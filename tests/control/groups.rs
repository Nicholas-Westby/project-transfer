use crate::{api_support::api, remote_support::*};
use serde_json::json;

#[test]
fn groups_use_local_order_and_distinguish_remote_commands() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let there = project(&pair.host, dh.path(), "garden");
    let here = project(&pair.sandbox, ds.path(), "garden");
    let remote = pair.offered(there, "Check", "echo private");
    let local = command(&pair.sandbox, here, "Check", "echo local");
    let api = api(&pair.sandbox);
    let path = "/v1/groups";
    assert_eq!(api.get(path, None).0, 401);
    // An edit whose body has no length would be read as no edit at all.
    let unsized_edit = api
        .raw("POST /v1/groups HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {token}\r\n\r\n");
    assert!(unsized_edit.starts_with("HTTP/1.1 411 "), "{unsized_edit}");
    let edit =
        |action, group| api.post(path, json!({"project":here,"action":action,"group":group}));
    assert_eq!(edit("create", "Work").0, 200);
    assert_eq!(edit("create", "work").0, 409);
    assert_eq!(edit("create", "Ungrouped").0, 409);
    assert_eq!(edit("create", "Build").0, 200);
    let move_to = |computer: Option<uuid::Uuid>, group| {
        api.post(path,json!({"project":"garden","action":"move","group":group,"command":"Check","computer":computer}))
    };
    assert_eq!(move_to(None, "Work").0, 200);
    assert_eq!(move_to(Some(pair.host_id), "Work").0, 200);
    let (code, result) = move_to(Some(pair.host_id), "Build");
    assert_eq!(code, 200, "{result}");
    assert_eq!(result["groups"][0]["commands"][0]["id"], json!(local));
    assert_eq!(result["groups"][1]["commands"][0]["id"], json!(remote));
    assert!(!result.to_string().contains("echo"));
    assert_eq!(move_to(None, "Missing").0, 404);
    assert_eq!(edit("delete", "Work").0, 200);
    let list = api.json(path).1;
    let p = &list["projects"][0];
    assert_eq!(p["ungrouped"][0]["id"], json!(local));
    assert_eq!(p["groups"][0]["commands"][0]["id"], json!(remote));
    assert_eq!(pair.sandbox.state().me.command_order[&here].groups.len(), 1);
    assert!(pair.host.state().me.command_order.is_empty());
}
