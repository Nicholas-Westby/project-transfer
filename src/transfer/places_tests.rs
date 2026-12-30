use super::*;
use crate::model::FolderId;
use uuid::Uuid;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// A project here, with each folder's id, name and place.
fn project(n: u128, name: &str, folders: &[(u128, &str, Option<&str>)]) -> Project {
    Project {
        id: id(n),
        name: name.into(),
        folders: folders
            .iter()
            .map(|(f, name, path)| Folder {
                id: id(*f),
                name: name.to_string(),
                local_path: path.map(Into::into),
            })
            .collect(),
        primary: folders.first().map_or(Uuid::nil(), |f| id(f.0)),
        commands: Vec::new(),
        last_transfer: None,
        description: Default::default(),
    }
}

/// What the other computer says of its project: each folder's id and
/// name, and whether it has a place for it.
fn theirs(name: &str, folders: &[(u128, &str, bool)]) -> RemoteProject {
    let folder = |(f, name, placed): &(u128, &str, bool)| RemoteFolder {
        id: id(*f),
        name: name.to_string(),
        path: placed.then(|| format!("/srv/{name}")),
        // A pull nobody looks over never goes by where the other
        // computer keeps a folder.
        home_hint: Some("elsewhere/under/home".into()),
        shown: None,
    };
    RemoteProject {
        name: name.into(),
        folders: folders.iter().map(folder).collect(),
        primary: folders.first().map_or(Uuid::nil(), |f| id(f.0)),
        description: Default::default(),
        last_with_you: false,
    }
}

fn summary(n: u128, name: &str) -> ProjectSummary {
    ProjectSummary {
        id: id(n),
        name: name.into(),
    }
}

/// Where a pull of the other computer's project 2 writes: each folder's
/// name, its place under `/home/sam`, and whether it is new.
fn places(
    local: &[Project],
    list: &[ProjectSummary],
    info: &RemoteProject,
) -> Vec<(String, String, bool)> {
    let dev = Path::new("/home/sam/Dev");
    let all = of_unseen_pull(local, dev, list, id(2), info, "Host").unwrap();
    let home = Path::new("/home/sam");
    all.into_iter()
        .map(|w| {
            let rest = w.path.strip_prefix(home).unwrap().components();
            let rest: Vec<_> = rest.map(|c| c.as_os_str().to_string_lossy()).collect();
            (w.name, rest.join("/"), w.new)
        })
        .collect()
}

fn at(name: &str, path: &str, new: bool) -> (String, String, bool) {
    (name.into(), path.into(), new)
}

#[test]
fn a_project_new_here_goes_under_the_projects_folder_by_its_folders_names() {
    let list = [summary(2, "Garden planner")];
    let one = theirs("Garden planner", &[(20, "app", true)]);
    assert_eq!(places(&[], &list, &one), [at("app", "Dev/app", true)]);
    // Several folders go into one named after the project. One the other
    // computer has no place for is left out of a pull.
    let folders = [(20, "app", true), (21, "docs", true), (22, "lost", false)];
    let more = theirs("Garden planner", &folders);
    assert_eq!(
        places(&[], &list, &more),
        [
            at("app", "Dev/Garden planner/app", true),
            at("docs", "Dev/Garden planner/docs", true)
        ]
    );
    // Another project's folder is never taken: the new one gets a number.
    let other = project(9, "Orchard", &[(90, "app", Some("/home/sam/Dev/app"))]);
    assert_eq!(
        places(&[other], &list, &one),
        [at("app", "Dev/app 2", true)]
    );
}

#[test]
fn a_project_that_is_here_by_its_id_keeps_its_places() {
    let list = [summary(2, "Garden")];
    let folders = [(20, "garden", true), (21, "docs", true), (22, "site", true)];
    let info = theirs("Garden", &folders);
    // Called something else here, with a folder the other computer
    // doesn't have, one without a place yet, and one that is new.
    let here = project(
        2,
        "Plot",
        &[
            (20, "beds", Some("/home/sam/work/beds")),
            (21, "docs", None),
            (29, "mine", Some("/home/sam/work/mine")),
        ],
    );
    assert_eq!(
        places(&[here], &list, &info),
        [
            at("beds", "work/beds", false),
            at("docs", "Dev/Plot/docs", true),
            at("site", "Dev/Plot/site", true)
        ]
    );
}

#[test]
fn a_first_pull_goes_into_the_one_project_here_of_that_name() {
    let list = [summary(2, "Garden")];
    let info = theirs("Garden", &[(20, "garden", true)]);
    let own = project(
        5,
        " garden ",
        &[(50, "Garden", Some("/home/sam/src/garden"))],
    );
    assert_eq!(
        places(std::slice::from_ref(&own), &list, &info),
        [at("Garden", "src/garden", false)]
    );
    // Folders are matched by name alone: one of another name stays this
    // computer's, and the other computer's gets a place of its own.
    let plot = project(5, "garden", &[(50, "plot", Some("/home/sam/work/plot"))]);
    assert_eq!(
        places(&[plot], &list, &info),
        [at("garden", "Dev/garden/garden", true)]
    );
}

#[test]
fn a_pull_is_not_matched_where_either_computer_has_two_of_the_name() {
    let info = theirs("garden", &[(20, "garden", true)]);
    let own = project(5, "garden", &[(50, "garden", Some("/home/sam/src/garden"))]);
    // The other computer has two: the pull makes a project of its own.
    let two = [summary(2, "garden"), summary(3, "Garden")];
    assert_eq!(
        places(std::slice::from_ref(&own), &two, &info),
        [at("garden", "Dev/garden", true)]
    );
    // This computer has two.
    let twin = project(6, "Garden", &[(60, "garden", Some("/home/sam/Dev/garden"))]);
    let list = [summary(2, "garden")];
    assert_eq!(
        places(&[own, twin], &list, &info),
        [at("garden", "Dev/garden 2", true)]
    );
}

#[test]
fn a_folder_only_this_computer_s_user_may_place_is_not_one_a_pull_writes_to() {
    use crate::remote_commands::{placed_by_user, pull_files};
    let list = [summary(2, "Garden")];
    let info = theirs("Garden", &[(20, "garden", true), (21, "docs", true)]);
    let mut here = project(2, "Garden", &[(20, "garden", Some("/home/sam/Dev/garden"))]);
    // Some computer pulls this project's files from this one.
    here.commands = vec![pull_files(&[id(77)], 0)];
    assert!(placed_by_user(&[], &here, id(21) as FolderId).is_some());
    assert_eq!(
        places(&[here], &list, &info),
        [at("garden", "Dev/garden", false)]
    );
}

#[test]
fn projects_that_changed_between_two_answers_give_no_place() {
    // This computer's project has the id asked about, which the other
    // computer's list no longer has: a pull would be matched with
    // another project there than the one it was told of.
    let here = project(2, "garden", &[(20, "garden", Some("/home/sam/Dev/garden"))]);
    let info = theirs("garden", &[(20, "garden", true)]);
    let dev = Path::new("/home/sam/Dev");
    let said = of_unseen_pull(&[here], dev, &[summary(3, "garden")], id(2), &info, "Host");
    assert_eq!(
        said.unwrap_err(),
        "Host's projects changed while it was asked. Ask for the list again."
    );
}

/// A pull stops before it compares anything when this computer can't
/// hold a folder under its name, so it writes nowhere.
#[test]
fn a_folder_name_this_computer_cannot_hold_gives_no_place() {
    let list = [summary(2, "Garden")];
    let info = theirs("Garden", &[(20, "garden", true), (21, "a/b", true)]);
    let dev = Path::new("/home/sam/Dev");
    let said = of_unseen_pull(&[], dev, &list, id(2), &info, "Host");
    assert_eq!(
        said.unwrap_err(),
        check_names(&info).unwrap_err().to_string(),
        "what the pull itself would say"
    );
    assert!(check_names(&theirs("Garden", &[(20, "garden", true)])).is_ok());
}
