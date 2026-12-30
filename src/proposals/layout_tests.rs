use super::*;
use crate::ignore_rules::{Conditional, ProjectIgnores};
use crate::model::groups::{CommandOrder, Group};
use crate::proposals::check::tests::{DESK, KEPT, LAPTOP, SITE, TOKEN, settings, site};
use serde_json::json;
use uuid::Uuid;

/// The settings of this computer. Site has Deploy, which only Desk may
/// run, in a group with a row that Desk runs, and ignore rules of its own.
fn arranged() -> InstanceSettings {
    let release = Group {
        name: "Release".into(),
        color: 4,
        rows: vec![Row::There(DESK, Uuid::from_u128(90)), Row::Here(KEPT)],
        folded: true,
        ..Group::default()
    };
    let notes = Group {
        name: "Notes".into(),
        depth: 1,
        ..Group::default()
    };
    let order = CommandOrder {
        alphabetical: true,
        groups: vec![release, notes],
        loose: vec![Row::There(LAPTOP, KEPT)],
        loose_folded: true,
    };
    let mut s = settings();
    s.command_order.insert(SITE, order);
    s.project_ignores.insert(
        SITE,
        ProjectIgnores {
            patterns: vec!["notes/".into()],
            conditional: vec![Conditional::new("gen/", "*.proto")],
        },
    );
    s.always_include.push("notes/keep/".into());
    s
}

#[test]
fn a_project_that_the_other_computer_has_not_shown_is_not_told() {
    for both in [&[][..], &[Uuid::from_u128(77)]] {
        assert!(layouts(&[site()], &arranged(), both).is_empty(), "{both:?}");
    }
}

/// All of what goes out: whatever is added to it later is another
/// computer's to read.
#[test]
fn a_layout_is_ids_names_groups_and_ignore_rules_and_nothing_else() {
    let told = layouts(&[site()], &arranged(), &[SITE]);
    let mut told = serde_json::to_value(&told).unwrap();
    let everywhere = told[0]["ignores"]["everywhere"].take();
    assert_eq!(
        told,
        json!([{
            "project": SITE,
            "groups": [
                {"name": "Release", "commands": [{"id": KEPT, "name": "Deploy"}]},
                {"name": "Release > Notes", "commands": []},
            ],
            "ungrouped": [{"id": TOKEN, "name": "API token"}],
            "ignores": {
                "own": {
                    "patterns": ["notes/"],
                    "conditional": [{"pattern": "gen/", "alongside": "*.proto"}],
                },
                "everywhere": null,
            },
        }])
    );
    assert_eq!(everywhere["always_include"], json!(["notes/keep/"]));
    let patterns = everywhere["patterns"].as_array().unwrap();
    assert!(patterns.contains(&json!("node_modules/")) && !patterns.contains(&json!("notes/")));
}

#[test]
fn a_deleted_command_is_not_told_and_a_project_never_arranged_is_one_list() {
    let mut p = site();
    p.commands[0].deleted = true;
    let told = layouts(&[p], &settings(), &[SITE]);
    let [only] = &told[..] else {
        panic!("{told:?}")
    };
    assert!(only.groups.is_empty());
    let ids: Vec<_> = only.ungrouped.iter().map(|r| r.id).collect();
    assert_eq!(ids, [KEPT]);
}
