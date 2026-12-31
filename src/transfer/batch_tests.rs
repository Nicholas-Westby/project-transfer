use super::*;
use crate::manifest::Plan;
use crate::transfer::{FolderPreview, TransferRequest};

/// Project `n`'s preview, writing each folder to the path given.
fn preview(n: u128, direction: Direction, dests: &[&str]) -> Preview {
    Preview {
        request: TransferRequest {
            peer: uuid::Uuid::nil(),
            project: uuid::Uuid::from_u128(n),
            direction,
            send_everything: false,
            only_chosen: false,
        },
        folders: dests
            .iter()
            .map(|dest| FolderPreview {
                folder: uuid::Uuid::from_u128(n),
                name: dest.rsplit(['/', '\\']).next().unwrap().into(),
                source_path: format!("/src/{n}"),
                dest_path: dest.to_string(),
                dest_will_be_created: true,
                plan: Plan::default(),
                skipped: vec![],
                left_in_place: vec![],
                replaced: vec![],
                leftovers: vec![],
                baseline: Default::default(),
                ..Default::default()
            })
            .collect(),
        left_out: vec![],
        warnings: vec![],
        link: None,
        description: false,
        description_left: false,
        sync: None,
        files_only: false,
        unseen: false,
        in_place: false,
    }
}

#[test]
fn two_projects_planning_the_same_folder_leave_out_the_later_one() {
    let web = preview(1, Direction::Pull, &["/home/me/Dev/app"]);
    let api = preview(2, Direction::Pull, &["/home/me/Dev/app"]);
    let docs = preview(3, Direction::Pull, &["/home/me/Dev/docs"]);
    let found = clashes(&[
        ("web", Some(&web)),
        ("api", Some(&api)),
        ("docs", Some(&docs)),
    ]);
    assert_eq!(found[0], None);
    let why = found[1].as_deref().unwrap();
    assert!(
        why.contains("`/home/me/Dev/app` here, where web goes too"),
        "{why}"
    );
    assert_eq!(found[2], None);
}

#[test]
fn a_folder_inside_another_projects_folder_clashes_whatever_its_case() {
    let outer = preview(1, Direction::Push, &["D:\\dev\\Garden"]);
    let inner = preview(2, Direction::Push, &["d:\\dev\\garden\\plants\\"]);
    let found = clashes(&[("outer", Some(&outer)), ("inner", Some(&inner))]);
    assert!(
        found[1]
            .as_deref()
            .unwrap()
            .contains("on the other computer")
    );
}

#[test]
fn only_folders_on_the_same_computer_clash() {
    // A push writes there and a pull here, so the same path is two places.
    let push = preview(1, Direction::Push, &["/data/app"]);
    let pull = preview(2, Direction::Pull, &["/data/app"]);
    let sibling = preview(3, Direction::Pull, &["/data/app2"]);
    let found = clashes(&[
        ("push", Some(&push)),
        ("pull", Some(&pull)),
        ("sibling", Some(&sibling)),
    ]);
    assert_eq!(found, vec![None, None, None]);
}

#[test]
fn the_same_project_twice_runs_once_and_a_left_out_one_blocks_nothing() {
    let first = preview(7, Direction::Push, &["/a"]);
    let again = preview(7, Direction::Push, &["/b"]);
    let found = clashes(&[
        ("first", Some(&first)),
        ("missing", None),
        ("again", Some(&again)),
    ]);
    assert_eq!(found[1], None);
    assert!(
        found[2]
            .as_deref()
            .unwrap()
            .contains("same project as first")
    );
    // One left out writes nothing, so the next may use its place.
    let later = preview(8, Direction::Push, &["/b/c"]);
    let found = clashes(&[
        ("first", Some(&first)),
        ("again", Some(&again)),
        ("later", Some(&later)),
    ]);
    assert_eq!(found[2], None);
}

#[test]
fn a_disk_top_holds_everything_on_it() {
    assert!(overlap("/", "/home/me"));
    assert!(overlap("C:\\", "c:\\Users\\me"));
    assert!(!overlap("/home/me/app", "/home/me/app2"));
    assert!(overlap("/home/me/app/", "/home/me/app"));
    // One folder to a Mac.
    assert!(overlap("/dev/Straße", "/dev/Strasse/app"));
}
