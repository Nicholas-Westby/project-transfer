//! Groups in groups: what goes where, and what a group shows with it.

use super::*;
use crate::model::project_groups::{MAIN, Part};

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// The group `n` in `into`, with the project of ten times its number.
fn make(g: &mut ProjectGroups, n: u128, name: &str, into: Option<u128>) -> Result<(), String> {
    g.apply(GroupEdit::Create {
        id: id(n),
        name: name.into(),
        into: into.map(id),
        projects: vec![id(10 * n)],
    })
}

/// Work { Clients { Old }, Tools }, Home. The project 99 is in Main.
fn some() -> ProjectGroups {
    let mut g = ProjectGroups::default();
    for (n, name, into) in [
        (1, "Work", None),
        (2, "Clients", Some(1)),
        (5, "Home", None),
        (3, "Old", Some(2)),
        (4, "Tools", Some(1)),
    ] {
        make(&mut g, n, name, into).unwrap();
    }
    g
}

/// The full name of each, in the order of the list.
fn names(g: &ProjectGroups) -> Vec<String> {
    let each = g.groups.iter().map(|one| g.full_name(Some(one.id)));
    each.collect()
}

#[test]
fn a_group_shows_what_is_in_the_groups_in_it() {
    let mut g = some();
    let all = [
        "Work",
        "Work > Clients",
        "Work > Clients > Old",
        "Work > Tools",
        "Home",
    ];
    assert_eq!(names(&g), all);
    assert_eq!(g.full_name(None), MAIN);
    assert!(g.lists(id(99)) && !g.lists(id(10)), "Main is none of them");
    g.apply(GroupEdit::Show(Some(id(2)))).unwrap();
    let lists = [10, 20, 30, 40, 50, 99].map(|n| g.lists(id(n)));
    assert_eq!(lists, [false, true, true, false, false, false]);
    assert!(g.holds(Some(id(1)), id(30)) && !g.holds(None, id(30)));
    assert_eq!(g.way(Some(id(3))), [id(1), id(2), id(3)]);
    assert_eq!(g.around(id(3)), Some(id(2)));
    assert!(g.leads_on(id(2)) && !g.leads_on(id(3)));
}

#[test]
fn a_folded_group_hides_what_is_in_it_and_the_one_that_shows_is_never_folded() {
    let mut g = some();
    let read = |g: &ProjectGroups| -> Vec<(Option<Uuid>, usize, bool, bool)> {
        let each = g.parts().into_iter();
        each.map(
            |Part {
                 id,
                 level,
                 heads,
                 open,
             }| (id, level, heads, open),
        )
        .collect()
    };
    assert_eq!(read(&g), [(None, 0, true, true)]);
    for edit in [
        GroupEdit::Show(Some(id(1))),
        GroupEdit::Fold(id(1), true),
        GroupEdit::Fold(id(2), true),
    ] {
        g.apply(edit).unwrap();
    }
    let want = [
        (Some(id(1)), 0, true, true),
        (Some(id(2)), 1, true, false),
        (Some(id(3)), 2, false, false),
        (Some(id(4)), 1, true, true),
    ];
    assert_eq!(read(&g), want);
    assert!(
        g.lists(id(30)),
        "it is there, under a heading that is folded"
    );
    g.apply(GroupEdit::Show(Some(id(2)))).unwrap();
    let want = [(Some(id(2)), 0, true, true), (Some(id(3)), 1, true, true)];
    assert_eq!(read(&g), want);
}

#[test]
fn a_group_moves_with_all_that_is_in_it() {
    let mut g = some();
    g.apply(GroupEdit::Put(id(2), Some(id(5)))).unwrap();
    let then = [
        "Work",
        "Work > Tools",
        "Home",
        "Home > Clients",
        "Home > Clients > Old",
    ];
    assert_eq!(names(&g), then);
    assert_eq!(g.of(id(30)), Some(id(3)));
    g.apply(GroupEdit::Put(id(3), None)).unwrap();
    assert_eq!(names(&g).last().map(String::as_str), Some("Old"));
}

#[test]
fn a_group_goes_neither_into_itself_nor_too_deep_nor_beside_its_name() {
    let mut g = some();
    let before = g.clone();
    for to in [1, 2, 3] {
        assert!(!g.fits(id(1), Some(id(to))));
        assert!(g.apply(GroupEdit::Put(id(1), Some(id(to)))).is_err());
    }
    assert!(g.apply(GroupEdit::Put(id(1), Some(id(77)))).is_err());
    assert_eq!(g, before);
    // One of its name is in Home, and a name counts only among those.
    make(&mut g, 6, "clients", Some(5)).unwrap();
    assert!(!g.fits(id(2), Some(id(5))));
    let why = g.apply(GroupEdit::Put(id(2), Some(id(5)))).unwrap_err();
    assert!(why.contains("called clients in Home"), "{why}");
    // Five levels, and nothing under the last.
    make(&mut g, 7, "Four", Some(3)).unwrap();
    make(&mut g, 8, "Five", Some(7)).unwrap();
    assert!(g.takes_groups(id(7)) && !g.takes_groups(id(8)));
    let why = make(&mut g, 9, "Six", Some(8)).unwrap_err();
    assert!(why.contains("too deep"), "{why}");
    assert_eq!(g.of(id(90)), None);
}

#[test]
fn a_group_changes_places_with_the_ones_beside_it_alone() {
    let mut g = some();
    g.apply(GroupEdit::Shift(id(4), true)).unwrap();
    let then = [
        "Work",
        "Work > Tools",
        "Work > Clients",
        "Work > Clients > Old",
        "Home",
    ];
    assert_eq!(names(&g), then);
    for (n, up) in [(4, true), (2, false), (3, true), (3, false), (5, false)] {
        g.apply(GroupEdit::Shift(id(n), up)).unwrap();
        assert_eq!(names(&g), then, "{n} is at that end");
    }
    g.apply(GroupEdit::Shift(id(5), true)).unwrap();
    assert_eq!(names(&g)[..2], ["Home", "Work"]);
}

#[test]
fn what_a_deleted_group_held_goes_to_the_one_it_was_in() {
    let mut g = some();
    make(&mut g, 6, "Old", Some(1)).unwrap();
    g.apply(GroupEdit::Show(Some(id(2)))).unwrap();
    g.apply(GroupEdit::Delete(id(2))).unwrap();
    let then = ["Work", "Work > Old 2", "Work > Tools", "Work > Old", "Home"];
    assert_eq!(names(&g), then);
    assert_eq!([g.of(id(20)), g.of(id(30))], [Some(id(1)), Some(id(3))]);
    assert_eq!(
        g.shown,
        Some(id(1)),
        "the list goes on with what is around it"
    );
    g.apply(GroupEdit::Delete(id(1))).unwrap();
    assert_eq!(names(&g), ["Old 2", "Tools", "Old", "Home"]);
    assert_eq!((g.of(id(10)), g.shown), (None, None));
}

/// A version from before writes no depth, and anyone may write any.
#[test]
fn groups_are_read_whatever_a_file_says() {
    let text = |rest: &str| {
        let one = |n: u32, rest: &str| {
            let id = Uuid::from_u128(n.into());
            format!(r#"{{"id":"{id}","name":"g{n}","projects":[]{rest}}}"#)
        };
        format!(
            r#"{{"groups":[{},{}],"shown":null}}"#,
            one(1, ""),
            one(2, rest)
        )
    };
    for (rest, depth) in [
        ("", 0),
        (r#","depth":1"#, 1),
        (r#","depth":9,"folded":true"#, 1),
    ] {
        let g: ProjectGroups = serde_json::from_str(&text(rest)).unwrap();
        assert_eq!(g.groups[1].depth, depth, "{rest}");
    }
    // Nothing new is written for groups that are in none.
    let g: ProjectGroups = serde_json::from_str(&text("")).unwrap();
    let written = serde_json::to_string(&g).unwrap();
    assert!(!written.contains("depth") && !written.contains("folded"));
}
