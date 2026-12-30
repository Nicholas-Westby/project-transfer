use super::*;
use crate::model::groups::Group;
use crate::proposals::check::tests::{DESK, KEPT, LAPTOP, SITE, TOKEN, site};
use serde_json::json;
use uuid::Uuid;

/// The order this computer keeps for Site: Deploy, which only Desk may
/// run, in a group with a row that Desk runs.
fn orders() -> BTreeMap<ProjectId, CommandOrder> {
    let release = Group {
        name: "Release".into(),
        color: 4,
        rows: vec![Row::There(DESK, Uuid::from_u128(90)), Row::Here(KEPT)],
        ..Group::default()
    };
    let order = CommandOrder {
        alphabetical: true,
        groups: vec![release],
        loose: vec![Row::There(LAPTOP, KEPT)],
        ..CommandOrder::default()
    };
    BTreeMap::from([(SITE, order)])
}

#[test]
fn a_project_that_the_other_computer_has_not_shown_is_not_told() {
    for both in [&[][..], &[Uuid::from_u128(77)]] {
        assert!(layouts(&[site()], &orders(), both).is_empty(), "{both:?}");
    }
}

/// All of what goes out: whatever is added to it later is another
/// computer's to read.
#[test]
fn a_layout_is_ids_names_and_groups_and_nothing_else() {
    let told = layouts(&[site()], &orders(), &[SITE]);
    assert_eq!(
        serde_json::to_value(&told).unwrap(),
        json!([{
            "project": SITE,
            "groups": [{"name": "Release", "commands": [{"id": KEPT, "name": "Deploy"}]}],
            "ungrouped": [{"id": TOKEN, "name": "API token"}],
        }])
    );
}

#[test]
fn a_deleted_command_is_not_told_and_a_project_never_arranged_is_one_list() {
    let mut p = site();
    p.commands[0].deleted = true;
    let told = layouts(&[p], &BTreeMap::new(), &[SITE]);
    let [only] = &told[..] else {
        panic!("{told:?}")
    };
    assert!(only.groups.is_empty());
    let ids: Vec<_> = only.ungrouped.iter().map(|r| r.id).collect();
    assert_eq!(ids, [KEPT]);
}
