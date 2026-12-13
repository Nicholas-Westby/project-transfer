use super::*;
use crate::model::Folder;
use std::path::PathBuf;

fn id(n: u128) -> uuid::Uuid {
    uuid::Uuid::from_u128(n)
}

fn project(n: u128, name: &str, at: Option<&str>) -> Project {
    let folder = Folder {
        id: id(n + 1),
        name: "app".into(),
        local_path: at.map(PathBuf::from),
    };
    Project {
        id: id(n),
        name: name.into(),
        primary: folder.id,
        folders: vec![folder],
        commands: Vec::new(),
        last_transfer: None,
        description: Default::default(),
    }
}

fn summary(n: u128, name: &str) -> ProjectSummary {
    ProjectSummary {
        id: id(n),
        name: name.into(),
    }
}

fn desktop<'a>(
    allows: Permissions,
    projects: &'a [ProjectSummary],
    offers: &'a [ProjectId],
) -> Computer<'a> {
    Computer {
        id: id(1),
        name: "Desktop",
        allows,
        projects,
        pull_offers: offers,
        push_offers: &[],
    }
}

const PUSH_ONLY: Permissions = Permissions {
    may_push_to_me: true,
    may_pull_from_me: false,
};

#[test]
fn each_project_on_either_computer_says_which_way_it_can_go() {
    let here = [
        project(10, "garden", Some("/home/me/Dev/garden/app")),
        project(20, "notes", None),
    ];
    // Garden there has another id and is matched by name; tide is only
    // there, and offered through Pull files.
    let theirs = [summary(50, "Garden"), summary(60, "tide")];
    let offers = [id(60)];
    let c = desktop(PUSH_ONLY, &theirs, &offers);
    let listed = listed(&here, &[c], vec![], Path::new("/home/me/Dev"));
    assert_eq!(listed["projects_folder"], "/home/me/Dev");
    let desk = &listed["computers"][0];
    assert_eq!(
        (&desk["computer"], &desk["lets_push"], &desk["lets_pull"]),
        (&json!("Desktop"), &json!(true), &json!(false))
    );
    let projects = desk["projects"].as_array().unwrap();
    let names: Vec<&str> = projects
        .iter()
        .map(|p| p["project"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["garden", "notes", "tide"]);
    assert_eq!(
        projects[0],
        json!({
            "project": "garden",
            "project_id": id(50),
            "here": true,
            "there": true,
            "push": true,
            "pull": false,
            "folders": [{ "name": "app", "path": "/home/me/Dev/garden/app" }],
        })
    );
    assert_eq!(
        (
            &projects[1]["there"],
            &projects[1]["push"],
            &projects[1]["folders"]
        ),
        (&json!(false), &json!(true), &json!([]))
    );
    assert_eq!(
        projects[2],
        json!({
            "project": "tide",
            "project_id": id(60),
            "here": false,
            "there": true,
            "push": false,
            "pull": true,
            "pull_files_only": true,
        })
    );
}

#[test]
fn a_computer_that_lets_this_one_do_nothing_lists_its_projects_all_the_same() {
    let theirs = [summary(50, "garden")];
    let c = desktop(Permissions::default(), &theirs, &[]);
    let listed = listed(
        &[],
        &[c],
        vec![json!({"computer": "Laptop"})],
        Path::new("/d"),
    );
    let garden = &listed["computers"][0]["projects"][0];
    assert_eq!(
        (&garden["push"], &garden["pull"]),
        (&json!(false), &json!(false))
    );
    assert_eq!(listed["unreachable"], json!([{"computer": "Laptop"}]));
}
