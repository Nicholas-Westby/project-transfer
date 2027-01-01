use super::*;
use crate::ui::proposal::item::{about, heading_of};
use uuid::Uuid;

/// What nobody saved isn't said to be there.
#[test]
fn a_rejected_item_is_not_said_to_have_changed_anything() {
    for kind in [Kind::Ignores, Kind::Groups, Kind::EditProject, Kind::New] {
        let line = decided(State::Rejected, kind, "", "Garden", "Desktop").unwrap();
        assert!(line.starts_with("Rejected: nothing"), "{kind:?}: {line}");
    }
}

fn project_item(create: bool, name: Option<&str>) -> Item {
    Item {
        project: Uuid::from_u128(7),
        note: String::new(),
        reason: "It has grown.".into(),
        what: What::Project(crate::proposals::ProjectEdit {
            create,
            name: name.map(String::from),
            description: Some("Plot plan".into()),
            add_folder: false,
        }),
        options: Default::default(),
        state: State::Waiting,
        rejection_reason: String::new(),
        problem: None,
    }
}

/// A change goes by the name its user knows, not by the one it would get.
#[test]
fn a_proposed_project_goes_by_its_name_in_the_title_the_heading_and_the_buttons() {
    let mut s = crate::ui::continuous_words::tests::state();
    s.projects.clear();
    let new = project_item(true, Some("Seed catalog"));
    let change = project_item(false, Some("Orchard"));
    assert_eq!(heading_of(&s, &new), "New project: Seed catalog");
    assert_eq!(about(&s, &new), "the new project Seed catalog");
    let p = crate::model::Project {
        id: change.project,
        name: "Garden".into(),
        folders: Vec::new(),
        primary: Uuid::nil(),
        commands: Vec::new(),
        last_transfer: None,
        description: Default::default(),
    };
    s.projects = vec![p];
    assert_eq!(heading_of(&s, &change), "Changes to project Garden");
    assert_eq!(about(&s, &change), "the changes to project Garden");
    let from = |item: Item| Received {
        id: Uuid::from_u128(1),
        from: Uuid::from_u128(2),
        from_name: "Desktop".into(),
        at_ms: 0,
        items: vec![item],
        reply: String::new(),
        done_at_ms: None,
    };
    let all = [
        (change, "Desktop proposes changes to project Garden"),
        (
            Item {
                project: Uuid::from_u128(8),
                ..new
            },
            "Desktop proposes a new project: Seed catalog",
        ),
    ];
    for (item, says) in all {
        assert_eq!(title(&from(item), &s), says);
    }
}
