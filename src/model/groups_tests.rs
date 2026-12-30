use super::*;

#[test]
fn a_remote_copy_cannot_displace_the_local_one() {
    let id = CommandId::new_v4();
    let here = Row::Here(id);
    let there = Row::There(InstanceId::new_v4(), id);
    let mut order = CommandOrder::default();
    order.include(&[here, there]);
    order.groups.push(Group::default());
    order.move_to(there, 0);
    order.include(&[here]);
    order.include(&[here, there]);
    assert_eq!(order.groups[0].rows, [there]);
    assert_eq!(order.loose, [here]);
    order.include(&[]);
    assert!(order.loose.is_empty());
}

fn row(n: u128) -> Row {
    Row::Here(CommandId::from_u128(n))
}

fn group(name: &str, depth: usize, row_at: u128) -> Group {
    Group {
        name: name.into(),
        color: row_at as usize,
        rows: vec![row(row_at)],
        depth,
        ..Group::default()
    }
}

/// Build { Release { Notes } }, Release, CI > CD, each with one row.
fn order() -> CommandOrder {
    CommandOrder {
        groups: vec![
            group("Build", 0, 0),
            group("Release", 1, 1),
            group("Notes", 2, 2),
            group("Release", 0, 3),
            group("CI > CD", 0, 4),
        ],
        ..CommandOrder::default()
    }
}

fn edited(order: &CommandOrder, action: Change) -> Result<CommandOrder, (u16, String)> {
    let mut order = order.clone();
    let end = apply(&mut order, action, Past::Refused, |_, _| Ok(row(1)));
    match end {
        Ok(()) => Ok(order),
        Err(Invalid::Position(n)) => Err((400, format!("1 to {n}"))),
        Err(Invalid::Other(code, why)) => Err((code, why)),
    }
}

/// Each with the ones it is in.
fn names(order: &CommandOrder) -> Vec<String> {
    let all = 0..order.groups.len();
    all.map(|i| outline::full_name(&order.groups, i)).collect()
}

/// A version from before has no such fields, and reads what is left of a
/// file from this one.
#[test]
fn an_order_of_groups_beside_each_other_is_saved_as_it_always_was() {
    let flat = CommandOrder {
        groups: vec![group("Build", 0, 0)],
        ..CommandOrder::default()
    };
    let saved = serde_json::to_value(&flat).unwrap();
    let before = serde_json::json!({
        "alphabetical": false,
        "groups": [{"name": "Build", "color": 0, "rows": [row(0)]}],
        "loose": [],
    });
    assert_eq!(saved, before);
    assert_eq!(
        serde_json::from_value::<CommandOrder>(before).unwrap(),
        flat
    );
    let mut deep = order();
    deep.fold(&Fold::All, true);
    let saved = serde_json::to_value(&deep).unwrap();
    assert_eq!(saved["groups"][2]["depth"], 2);
    assert_eq!(serde_json::from_value::<CommandOrder>(saved).unwrap(), deep);
}

/// It drops how deep each is, and refuses an order with two of one name in
/// one place, as this one does.
#[test]
fn what_a_version_from_before_left_of_an_order_is_one_that_can_be_saved() {
    let mut saved = serde_json::to_value(order()).unwrap();
    for g in saved["groups"].as_array_mut().unwrap() {
        g.as_object_mut().unwrap().remove("depth");
    }
    let read: CommandOrder = serde_json::from_value(saved).unwrap();
    let then = ["Build", "Release", "Notes", "Release 2", "CI > CD"];
    assert_eq!(names(&read), then);
    assert!(read.valid());
}

/// Programs name a group by the way to it, and nothing says which of two
/// they mean that go by one.
#[test]
fn no_name_can_read_like_the_way_to_another_group() {
    let mut order = order();
    assert!(order.valid());
    order.groups[4].name = "build>Release".into();
    assert!(!order.valid());
    order.groups[4].name = "Build > Release > More".into();
    assert!(order.valid());
}

#[test]
fn a_group_goes_by_the_whole_way_to_it_or_by_a_name_only_it_has() {
    let order = order();
    for (given, at) in [
        ("Build", 0),
        ("build > release", 1),
        ("Build>Release > Notes", 2),
        ("Notes", 2),
        // The outermost one of that name, as in a list from before.
        ("Release", 3),
        ("> Release", 3),
        ("CI > CD", 4),
    ] {
        assert_eq!(find(&order.groups, given).ok(), Some(at), "{given}");
    }
    for given in ["", ">", "Release > Notes", "> Notes", "CD", "Build >"] {
        assert!(find(&order.groups, given).is_err(), "{given}");
    }
    let mut two = order;
    two.groups[3].name = "Tests".into();
    two.groups.push(group("Release", 1, 5));
    let why = edited(
        &two,
        Change::Delete {
            group: "Release".into(),
        },
    )
    .unwrap_err();
    assert_eq!(why.0, 409);
    assert!(why.1.contains("Build > Release"), "{}", why.1);
}

#[test]
fn a_group_is_made_with_the_ones_it_is_in() {
    let made = |name: &str| edited(&order(), Change::Create { group: name.into() });
    let after = made("Build > Checks").unwrap();
    assert_eq!(
        names(&after)[..4],
        [
            "Build",
            "Build > Release",
            "Build > Release > Notes",
            "Build > Checks"
        ]
    );
    assert_eq!(after.groups[3].color, 5);
    let after = made("Deploy > Staging > Smoke").unwrap();
    assert_eq!(
        names(&after)[5..],
        ["Deploy", "Deploy > Staging", "Deploy > Staging > Smoke"]
    );
    // A name with that sign in it is one group's, and stays that.
    let after = made("CI > CD > Nightly").unwrap();
    assert_eq!(names(&after)[4..], ["CI > CD", "CI > CD > Nightly"]);
    assert_eq!((after.groups[4].depth, after.groups[5].depth), (0, 1));
    for (name, code) in [
        ("Build", 409),
        ("Build > release", 409),
        ("CI>CD", 409),
        ("Build > Ungrouped", 409),
        ("Build > ", 400),
        ("Build >  > Checks", 400),
        (">", 400),
        ("a > b > c > d > e > f", 400),
    ] {
        assert_eq!(made(name).unwrap_err().0, code, "{name}");
    }
    assert!(made("a > b > c > d > e").is_ok());
}

/// As `mv` does.
#[test]
fn a_new_name_with_a_way_in_it_moves_the_group_there() {
    let rename = |group: &str, name: &str| {
        let (group, name) = (group.into(), name.into());
        edited(&order(), Change::Rename { group, name })
    };
    let after = rename("Build > Release", "Ship").unwrap();
    assert_eq!(after.groups[1].name, "Ship");
    assert_eq!(after.groups[1].depth, 1);
    // Where it is already: it keeps its place there.
    let after = rename("Build", "Make").unwrap();
    assert_eq!(names(&after)[2], "Make > Release > Notes");
    let after = rename("Notes", "Build > Notes").unwrap();
    assert_eq!(names(&after)[1..3], ["Build > Release", "Build > Notes"]);
    let after = rename("> Release", "Build > Release > Old").unwrap();
    assert_eq!(names(&after)[3], "Build > Release > Old");
    assert_eq!(after.groups[3].rows, [row(3)]);
    let after = rename("Notes", "> Notes").unwrap();
    assert_eq!(names(&after)[4], "Notes");
    for (group, name, code) in [
        ("> Release", "Build > Release", 409),
        ("Notes", "Nowhere > Notes", 404),
        ("Build", "Build > Release > Build", 400),
        ("Build", "Ungrouped", 409),
        ("Notes", "Build > ", 400),
    ] {
        assert_eq!(
            rename(group, name).unwrap_err().0,
            code,
            "{group} to {name}"
        );
    }
}

#[test]
fn what_a_removed_group_held_goes_to_the_one_it_was_in() {
    let gone = |group: &str| {
        edited(
            &order(),
            Change::Delete {
                group: group.into(),
            },
        )
    };
    let after = gone("Build > Release").unwrap();
    assert_eq!(names(&after)[..2], ["Build", "Build > Notes"]);
    assert_eq!(after.groups[0].rows, [row(0), row(1)]);
    assert!(after.loose.is_empty());
    let after = gone("CI > CD").unwrap();
    assert_eq!(after.loose, [row(4)]);
    // Its Release would stand beside the other one.
    let after = gone("Build").unwrap();
    let then = ["Release 2", "Release 2 > Notes", "Release"];
    assert_eq!(names(&after)[..3], then);
}

#[test]
fn a_position_is_among_the_groups_beside_it() {
    let to = |group: &str, position| {
        let group = group.into();
        edited(&order(), Change::Reorder { group, position })
    };
    assert_eq!(names(&to("Build", 2).unwrap())[..2], ["Release", "Build"]);
    assert_eq!(to("Notes", 1).unwrap(), order());
    assert_eq!(to("Notes", 2).unwrap_err().1, "1 to 1");
    assert_eq!(to("Build", 4).unwrap_err().1, "1 to 3");
}

#[test]
fn a_fold_is_no_new_order() {
    let was = order();
    let mut order = was.clone();
    order.fold(&Fold::Group("Build > Release".into()), true);
    order.fold(&Fold::Group("Gone".into()), true);
    order.fold(&Fold::Ungrouped, true);
    let folded: Vec<_> = order.groups.iter().map(|g| g.folded).collect();
    assert_eq!(folded, [false, true, false, false, false]);
    assert!(order.loose_folded);
    assert_ne!(order, was);
    assert_eq!(order.open(), was);
}

#[test]
fn what_is_in_a_folded_group_is_not_in_sight() {
    let mut order = order();
    order.loose = vec![row(9)];
    let seen = |order: &CommandOrder| -> Vec<Row> { order.unfolded().concat() };
    let rows = |all: &[u128]| all.iter().map(|n| row(*n)).collect::<Vec<_>>();
    assert_eq!(seen(&order), rows(&[0, 1, 2, 3, 4, 9]));
    order.fold(&Fold::Group("Build > Release".into()), true);
    assert_eq!(seen(&order), rows(&[0, 3, 4, 9]));
    // The one it is in hides it whether it is folded itself or not.
    order.fold(&Fold::Group("Build".into()), true);
    order.fold(&Fold::Group("Build > Release".into()), false);
    order.fold(&Fold::Ungrouped, true);
    assert_eq!(seen(&order), rows(&[3, 4]));
    order.groups.clear();
    assert_eq!(seen(&order), rows(&[9]));
}
