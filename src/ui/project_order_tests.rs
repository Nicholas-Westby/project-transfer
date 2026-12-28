use super::*;
use crate::model::{Direction, TransferRecord};

fn id(n: u128) -> ProjectId {
    uuid::Uuid::from_u128(n)
}

fn project(n: u128, name: &str, transferred: Option<i64>) -> Project {
    Project {
        id: id(n),
        name: name.into(),
        folders: vec![],
        primary: id(100 + n),
        commands: vec![],
        last_transfer: transferred.map(|at_ms| TransferRecord {
            at_ms,
            peer: id(50),
            direction: Direction::Push,
            files: 1,
            by_peer: false,
        }),
        description: Default::default(),
    }
}

/// In the order added: web, api, docs (never transferred), Zines.
fn projects() -> Vec<Project> {
    vec![
        project(1, "web", Some(2_000)),
        project(2, "api", Some(9_000)),
        project(3, "docs", None),
        project(4, "Zines", Some(5_000)),
    ]
}

fn names(list: &[&Project]) -> Vec<String> {
    list.iter().map(|p| p.name.clone()).collect()
}

#[test]
fn each_sort_orders_the_projects_its_own_way() {
    let all = projects();
    let by = |sort| names(&sorted(&all, sort, &[]));
    assert_eq!(by(ProjectSort::Added), ["web", "api", "docs", "Zines"]);
    assert_eq!(by(ProjectSort::Name), ["api", "docs", "web", "Zines"]);
    // Never transferred comes last.
    assert_eq!(
        by(ProjectSort::Transferred),
        ["api", "Zines", "web", "docs"]
    );
}

#[test]
fn manual_order_puts_projects_never_dragged_last_in_the_order_added() {
    let all = projects();
    // `docs` came after the last drag; id 9 is a project removed since.
    let manual = [id(4), id(9), id(1), id(2)];
    let list = sorted(&all, ProjectSort::Manual, &manual);
    assert_eq!(names(&list), ["Zines", "web", "api", "docs"]);
    // Nothing dragged yet: the order added.
    let list = sorted(&all, ProjectSort::Manual, &[]);
    assert_eq!(names(&list), ["web", "api", "docs", "Zines"]);
}

#[test]
fn ties_keep_the_order_added() {
    let all = vec![
        project(1, "Notes", None),
        project(2, "notes", Some(7)),
        project(3, "Atlas", Some(7)),
    ];
    let by = |sort| names(&sorted(&all, sort, &[]));
    assert_eq!(by(ProjectSort::Name), ["Atlas", "Notes", "notes"]);
    assert_eq!(by(ProjectSort::Transferred), ["notes", "Atlas", "Notes"]);
}

#[test]
fn an_order_of_one_group_leaves_the_others_where_they_are() {
    let ids: Vec<ProjectId> = (0..5).map(uuid::Uuid::from_u128).collect();
    let part = [ids[4], ids[0], ids[2]];
    let want = [ids[4], ids[1], ids[0], ids[3], ids[2]];
    assert_eq!(woven(&ids, &part), want);
}
