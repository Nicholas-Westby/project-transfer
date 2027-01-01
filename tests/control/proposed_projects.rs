use crate::api_support::api;
use crate::proposal_support::*;
use crate::remote_support::*;
use project_transfer::core::Action;
use project_transfer::model::Permissions;
use project_transfer::proposals::{Decision, What};
use serde_json::json;

#[test]
fn projects_require_local_review_and_the_host_chooses_its_folder() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    let host = &pair.host;
    let folder = dh.path().join("local-project");
    std::fs::create_dir(&folder).unwrap();
    let new = json!({"project":"Garden", "create_project":true, "description":"Plot plan"});
    let mut unsafe_choice = new.clone();
    unsafe_choice["folder"] = json!(folder);
    assert_eq!(propose(&api, json!({"items":[unsafe_choice]})).0, 400);
    let id = proposed(&api, json!({"items":[new]}));
    let r = waiting(host);
    let item = &r.items[0];
    let What::Project(edit) = &item.what else {
        panic!()
    };
    assert!(host.state().projects.is_empty());
    assert!(edit.review(item, &[], None).is_err());
    let shown = edit.review(item, &[], Some(&folder)).unwrap();
    let approve = Decision::Project {
        shown,
        folder: Some(folder.clone()),
    };
    send(host, &r, vec![(0, approve)], "");
    let answer = asked(&api, &id);
    assert_eq!(answer["items"][0]["state"], "accepted", "{answer}");
    assert_eq!(answer["items"][0]["project_id"], json!(item.project));
    assert!(!answer.to_string().contains("local-project"));
    let p = host.state().projects[0].clone();
    assert_eq!(p.description.text, "Plot plan");
    assert_eq!(p.folders[0].local_path, Some(folder));
    assert!(p.commands.is_empty());

    let change =
        json!({"project":p.id, "edit_project":true, "name":"Orchard","description":"Fruit trees"});
    assert_eq!(propose(&api, json!({"items":[change]})).0, 400);
    let mut change = change;
    change["reason"] = json!("The project now includes the orchard.");
    let id = proposed(&api, json!({"items":[change]}));
    let r = waiting(host);
    let item = &r.items[0];
    let What::Project(edit) = &item.what else {
        panic!()
    };
    let decision = || {
        let shown = edit.review(item, &host.state().projects, None).unwrap();
        Decision::Project {
            shown,
            folder: None,
        }
    };
    let stale = decision();
    host.act(Action::RenameProject(p.id, "Local change".into()));
    host.settle();
    send(host, &r, vec![(0, stale)], "");
    assert_eq!(host.state().projects[0].name, "Local change");
    assert!(waiting(host).items[0].problem.is_some());
    send(host, &r, vec![(0, decision())], "");
    assert_eq!(asked(&api, &id)["items"][0]["state"], "accepted");
    let edited = host.state().projects[0].clone();
    assert_eq!(edited.name, "Orchard");
    assert_eq!(edited.description.text, "Fruit trees");
    assert_eq!(edited.folders, p.folders);
}

#[test]
fn a_later_decision_does_not_overwrite_the_reason_for_an_earlier_rejection() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    project(&pair.host, dh.path(), "garden");
    let id = proposed(
        &api,
        json!({"items":[new_one("garden","Build"),new_one("garden","Test")]}),
    );
    let r = waiting(&pair.host);
    for (at, reason) in ["Use the existing build.", "Run the suite locally."]
        .iter()
        .enumerate()
    {
        send(
            &pair.host,
            &r,
            vec![(at, Decision::Reject(reason.to_string()))],
            "Thanks",
        );
        let answer = asked(&api, &id);
        assert_eq!(answer["items"][at]["rejection_reason"], *reason);
        assert_eq!(
            answer["items"][0]["rejection_reason"],
            "Use the existing build."
        );
        assert_eq!(answer["reply"], "Thanks");
    }
}

/// What the sheet shows of a command has its project's name in it, and an
/// Accept holds it to that.
#[test]
fn a_rename_is_accepted_at_once_with_a_new_command_of_the_same_project() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    let host = &pair.host;
    let garden = project(host, dh.path(), "garden");
    let more = dh.path().join("seeds");
    std::fs::create_dir(&more).unwrap();
    let rename = json!({"project": "garden", "edit_project": true, "name": "Orchard",
        "add_folder": true, "reason": "It has fruit trees now."});
    let id = proposed(&api, json!({"items": [rename, new_one("garden", "Lint")]}));
    let r = waiting(host);
    let What::Project(edit) = &r.items[0].what else {
        panic!("{:?}", r.items[0].what)
    };
    let projects = host.state().projects.clone();
    let renamed = Decision::Project {
        shown: edit.review(&r.items[0], &projects, Some(&more)).unwrap(),
        folder: Some(more.clone()),
    };
    let added = as_shown(&host.state(), &r, 1);
    send(host, &r, vec![(0, renamed), (1, added)], "");
    let answer = asked(&api, &id);
    for at in 0..2 {
        assert_eq!(answer["items"][at]["state"], "accepted", "{answer}");
    }
    assert!(named(host, garden, "Lint").is_some());
    let p = host.state().project(garden).unwrap().clone();
    assert_eq!((&*p.name, p.folders.len()), ("Orchard", 2));
    let said = host.state().activity.iter().any(|a| {
        a.text
            .starts_with("Renamed project `garden` to `Orchard` and added folder `seeds` (")
            && a.text.ends_with("proposed.")
    });
    assert!(said, "{:?}", host.state().activity);
}

/// Its user gives the new project the name that another one has here, and a
/// project is found by its name on the other computer too.
#[test]
fn an_accepted_project_that_was_renamed_moves_no_other_one() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let (host, sandbox) = (&pair.host, &pair.sandbox);
    let both = Permissions {
        may_push_to_me: true,
        may_pull_from_me: true,
    };
    host.act(Action::SetAllows(pair.sandbox_id, both));
    host.settle();
    let api = api(sandbox);
    let secrets = project(sandbox, ds.path(), "secrets");
    let here = sandbox.state().project(secrets).unwrap().folders[0].clone();
    let key = here.local_path.unwrap().join("key.txt");
    std::fs::write(&key, "s3cret").unwrap();
    let id = proposed(
        &api,
        json!({"items": [{"project": "Garden", "create_project": true}]}),
    );
    let r = waiting(host);
    let folder = dh.path().join("new garden");
    std::fs::create_dir(&folder).unwrap();
    let What::Project(edit) = &r.items[0].what else {
        panic!("{:?}", r.items[0].what)
    };
    let shown = edit.review(&r.items[0], &[], Some(&folder)).unwrap();
    let accept = Decision::Project {
        shown,
        folder: Some(folder.clone()),
    };
    send(host, &r, vec![(0, accept)], "");
    let given = asked(&api, &id)["items"][0]["project_id"].clone();
    let there = given.as_str().unwrap().parse().unwrap();
    let called = |name: &str| {
        host.act(Action::RenameProject(there, name.into()));
        host.settle();
    };
    let both_ways = |want: u16| {
        for direction in ["push", "pull"] {
            let ask = json!({"direction": direction, "project": given});
            let (code, answer) = api.transfer(ask);
            assert_eq!(code, want, "{answer}");
        }
        let (code, answer) = api.post("/v1/compare", json!({"project": given}));
        assert_eq!(code, want, "{answer}");
    };
    called("secrets");
    both_ways(409);
    assert!(std::fs::read_dir(&folder).unwrap().next().is_none());

    // Once it is here too, its id stands for nothing else, whatever it is
    // called on either computer.
    called("Fruit");
    std::fs::write(folder.join("plums.txt"), "four").unwrap();
    let (code, answer) = api.transfer(json!({"direction": "pull", "project": given}));
    assert_eq!(code, 200, "{answer}");
    both_ways(200);
    called("secrets");
    both_ways(200);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    assert_eq!(std::fs::read_to_string(key).unwrap(), "s3cret");
}
