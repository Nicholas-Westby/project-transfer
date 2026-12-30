use super::*;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn with(name: &str, group: u128, projects: &[u128]) -> ProjectGroups {
    let mut g = ProjectGroups::default();
    let projects = projects.iter().map(|n| id(*n)).collect();
    let name = name.to_owned();
    let made = GroupEdit::Create {
        id: id(group),
        name,
        into: None,
        projects,
    };
    g.apply(made).unwrap();
    g
}

#[test]
fn a_group_goes_one_place_up_or_down_and_no_further() {
    let mut g = with(ARCHIVE, 1, &[10]);
    g.apply(GroupEdit::Create {
        id: id(2),
        name: "Work".into(),
        into: None,
        projects: vec![],
    })
    .unwrap();
    let mut after = |n, up| {
        g.apply(GroupEdit::Shift(id(n), up)).unwrap();
        g.groups.iter().map(|g| g.id).collect::<Vec<_>>()
    };
    assert_eq!(after(2, true), [id(2), id(1)]);
    assert_eq!(after(2, true), [id(2), id(1)]);
    assert_eq!(after(1, false), [id(2), id(1)]);
    assert_eq!(after(2, false), [id(1), id(2)]);
    assert_eq!(g.of(id(10)), Some(id(1)));
}

#[test]
fn a_project_is_in_one_group_at_a_time_and_main_is_none_of_them() {
    let mut g = with(ARCHIVE, 1, &[10, 11]);
    g.apply(GroupEdit::Create {
        id: id(2),
        name: " Work ".into(),
        into: None,
        projects: vec![id(11)],
    })
    .unwrap();
    assert_eq!(g.groups[1].name, "Work");
    assert_eq!([g.of(id(10)), g.of(id(11))], [Some(id(1)), Some(id(2))]);
    assert!(g.lists(id(12)) && !g.lists(id(10)), "Main shows first");
    g.apply(GroupEdit::Show(Some(id(1)))).unwrap();
    assert!(g.lists(id(10)) && !g.lists(id(12)));
    g.apply(GroupEdit::Move(vec![id(10)], None)).unwrap();
    assert_eq!(g.of(id(10)), None);
}

#[test]
fn deleting_the_group_that_shows_goes_back_to_main_with_its_projects() {
    let mut g = with(ARCHIVE, 1, &[10]);
    g.apply(GroupEdit::Show(Some(id(1)))).unwrap();
    g.apply(GroupEdit::Delete(id(1))).unwrap();
    assert_eq!(g, ProjectGroups::default());
    assert!(g.lists(id(10)));
}

#[test]
fn a_name_is_visible_unique_and_not_main() {
    let mut g = with(ARCHIVE, 1, &[]);
    for name in ["", "  ", "archive ", "MAIN", "a\u{200b}b"] {
        let why = g.apply(GroupEdit::Rename(id(2), name.into()));
        assert!(why.is_err(), "{name:?}");
    }
    assert!(g.problem(&"n".repeat(61), None, None).is_some());
    // A group may keep its name, or change its case.
    let rename = GroupEdit::Rename(id(1), "ARCHIVE".into());
    assert_eq!(g.apply(rename), Ok(()));
}

#[test]
fn a_group_that_is_gone_takes_no_project_and_does_not_show() {
    let mut g = with(ARCHIVE, 1, &[10]);
    let before = g.clone();
    assert!(g.apply(GroupEdit::Move(vec![id(10)], Some(id(9)))).is_err());
    assert!(g.apply(GroupEdit::Show(Some(id(9)))).is_err());
    assert_eq!(g, before);
    g.shown = Some(id(9));
    assert!(g.lists(id(12)), "a file that names no group shows Main");
}

#[test]
fn a_project_that_takes_another_id_stays_in_its_group() {
    let mut g = with(ARCHIVE, 1, &[10, 11]);
    g.follow(id(10), id(20));
    assert_eq!(g.groups[0].projects, [id(20), id(11)]);
    g.follow(id(12), id(11));
    assert_eq!(g.of(id(11)), Some(id(1)), "one that is in none moves none");
}
