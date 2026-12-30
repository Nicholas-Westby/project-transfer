//! The help's part on pushing and pulling, held to what the API lists and
//! answers.

use super::tests::{ends, example, keys, sent};
use crate::control::compare_body::CompareBody;
use crate::control::compare_said::{Named, answer};
use crate::control::ends::with_ends;
use crate::control::job::Job;
use crate::control::projects::{Computer, listed};
use crate::control::pull::{Planned, PullEnd, pull_result};
use crate::control::transfer_body::TransferBody;
use crate::model::{Direction, Folder, Permissions, Project};
use crate::protocol::ProjectSummary;
use crate::transfer::Summary;
use crate::transfer::compare::Compared;
use std::path::Path;

#[test]
fn the_list_of_projects_is_what_the_api_lists() {
    let shown = &example("\"lets_push\"");
    let id = uuid::Uuid::from_u128(1);
    let mine = Project {
        id,
        name: "garden-planner".into(),
        folders: vec![Folder {
            id,
            name: "app".into(),
            local_path: Some("/home/me/Dev/garden-planner/app".into()),
        }],
        primary: id,
        commands: Vec::new(),
        last_transfer: None,
        description: Default::default(),
    };
    let theirs = [ProjectSummary {
        id,
        name: "garden-planner".into(),
    }];
    let desk = Computer {
        id: uuid::Uuid::nil(),
        name: "Desktop Swift Heron",
        allows: Permissions {
            may_push_to_me: true,
            may_pull_from_me: false,
        },
        projects: &theirs,
        pull_offers: &[id],
        push_offers: &[],
    };
    let real = listed(&[mine], &[desk], vec![], Path::new("/home/me/Dev"));
    assert_eq!(keys(shown), keys(&real));
    let (one, real_one) = (&shown["computers"][0], &real["computers"][0]);
    assert_eq!(keys(one), keys(real_one));
    let (p, real_p) = (&one["projects"][0], &real_one["projects"][0]);
    assert_eq!(keys(p), keys(real_p));
    for key in [
        "here",
        "there",
        "push",
        "pull",
        "pull_files_only",
        "folders",
    ] {
        assert_eq!(p[key], real_p[key], "{key}");
    }
}

#[test]
fn the_example_of_a_transfer_is_one_and_its_answer_is_what_a_push_gets() {
    let ask = TransferBody::read(&sent("/v1/transfer", "")).unwrap();
    assert_eq!(ask.direction, Direction::Push);
    let shown = &example("\"pushed\"");
    let job = |direction| Job {
        direction,
        computer: uuid::Uuid::nil(),
        computer_name: "Desktop Swift Heron".into(),
        project: uuid::Uuid::nil(),
        project_name: "garden-planner".into(),
        command: None,
    };
    let plan = Planned {
        folders: vec![("app".into(), "/Users/sam/garden-planner/app".into())],
        ..Default::default()
    };
    let done = Summary {
        files: 3,
        bytes: 1_500_000,
        ..Default::default()
    };
    let took = std::time::Duration::from_millis(2140);
    let done = PullEnd::Done(done);
    let real = pull_result(&job(Direction::Push), &plan, &done, ask.timeout, took);
    let (me, there) = ends();
    let real = with_ends(real, Direction::Push, &me, &there);
    assert_eq!(keys(shown), keys(&real));
    assert_eq!((&shown["from"], &shown["to"]), (&real["from"], &real["to"]));
    assert_eq!(keys(&shown["pushed"]), keys(&real["pushed"]));
    assert_eq!(shown["stdout"], real["stdout"]);
    // Each count is in the text, and a pull's has the names it says.
    let text = super::tests::text();
    let (_, said) = text
        .split_once("- `exit_code` is 1 when something failed")
        .unwrap();
    for key in keys(&real["pushed"]) {
        let plain = ["files", "bytes", "folders", "removed", "ignored_files"];
        let told = said.contains(&format!("`{key}`"));
        assert!(told || plain.contains(&&*key), "{key}");
    }
    let pull = pull_result(&job(Direction::Pull), &plan, &done, ask.timeout, took);
    let pushed = keys(&real["pushed"]).into_iter();
    let mut as_pulled: Vec<String> = pushed
        .map(|key| key.replace("only_there", "only_here"))
        .collect();
    as_pulled.sort();
    assert_eq!(keys(&pull["pulled"]), as_pulled);
}

#[test]
fn the_example_of_a_compare_is_one_and_its_answer_is_what_a_compare_gets() {
    let ask = CompareBody::read(&sent("/v1/compare", "")).unwrap();
    assert_eq!(ask.project, "garden-planner");
    let shown = &example("\"changed_on_both\"");
    let named = Named {
        computer: uuid::Uuid::nil(),
        computer_name: "Desktop Swift Heron",
        project: uuid::Uuid::nil(),
        project_name: "garden-planner",
        push: true,
        pull: true,
    };
    let mut found = Compared {
        here: true,
        there: true,
        recorded: true,
        ..Default::default()
    };
    let paths = &mut found.paths;
    paths.here.changed.push("app/notes.md".into());
    paths.there.added.push("app/beds.csv".into());
    paths.there.changed.push("app/plan.md".into());
    let real = answer(&named, &found, std::time::Duration::from_millis(310));
    assert_eq!(keys(shown), keys(&real));
    assert_eq!(keys(&shown["changed_here"]), keys(&real["changed_here"]));
    for key in [
        "here",
        "there",
        "push",
        "pull",
        "same",
        "changed_here",
        "changed_there",
        "changed_on_both",
        "recorded",
        "unrecorded",
        "truncated",
        "stdout",
    ] {
        assert_eq!(shown[key], real[key], "{key}");
    }
}
