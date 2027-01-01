//! Proposed projects, as the computer they go to holds them to its rules.

use super::super::check::tests::{check, new, problems, site};
use super::super::{Proposed, ProposedItem, What};
use super::ProjectEdit;
use crate::model::Project;
use uuid::Uuid;

fn proposed(edit: ProjectEdit) -> ProposedItem {
    ProposedItem {
        project: site().id,
        reason: "It has grown into this.".into(),
        what: Proposed::Project(edit),
        ..new("", "", &[])
    }
}

/// A new project called `name`.
fn create(name: &str) -> ProposedItem {
    proposed(ProjectEdit {
        create: true,
        name: Some(name.into()),
        description: None,
        add_folder: false,
    })
}

/// A change of the project there is to `name` and `description`.
fn edit(name: Option<&str>, description: Option<&str>) -> ProposedItem {
    proposed(ProjectEdit {
        create: false,
        name: name.map(String::from),
        description: description.map(String::from),
        add_folder: false,
    })
}

/// Why `items` are turned away, for each that is wrong.
fn why(items: &[ProposedItem]) -> Vec<(usize, String)> {
    problems(check(items, &[site()]))
}

#[test]
fn a_projects_words_are_kept_without_what_nobody_sees_round_them() {
    let mut item = create("  Seed   catalog\n");
    let Proposed::Project(e) = &mut item.what else {
        unreachable!()
    };
    e.description = Some("\n\n\n  Seeds to order \n\n\n\n".into());
    let kept = check(&[item], &[site()]).unwrap();
    let What::Project(e) = &kept[0].what else {
        panic!("{:?}", kept[0].what)
    };
    assert_eq!(e.name.as_deref(), Some("Seed catalog"));
    assert_eq!(e.description.as_deref(), Some("Seeds to order"));
    assert_ne!(kept[0].project, site().id, "this computer makes the id");
}

#[test]
fn a_projects_name_is_held_to_what_every_proposed_name_is() {
    for (name, says) in [
        ("   ", "Give the project a name."),
        ("Format · tools", "`·` between spaces"),
        ("Gar\u{200b}den", "The name"),
        ("SITE", "has a project named `Site` already"),
    ] {
        let why = why(&[create(name)]);
        assert!(why[0].1.contains(says), "{name}: {why:?}");
    }
    let long = why(&[create(&"n".repeat(101))]);
    assert!(long[0].1.contains("over 100 characters"), "{long:?}");
}

#[test]
fn an_edit_that_changes_nothing_or_comes_twice_is_turned_away() {
    let same = why(&[edit(Some("Site"), Some(""))]);
    assert_eq!(
        same[0].1,
        "It changes nothing: `Site` is like that already."
    );
    let none = why(&[edit(None, None)]);
    assert!(none[0].1.starts_with("It changes nothing."), "{none:?}");
    // Another case of its own name is a change, and clashes with nobody.
    assert!(check(&[edit(Some("SITE"), None)], &[site()]).is_ok());

    let twice = why(&[edit(Some("Web"), None), edit(None, Some("Pages"))]);
    assert_eq!(
        twice[0],
        (1, "Put the changes to this project in one item.".into())
    );
    let alike = why(&[create("Seeds"), create("seeds")]);
    assert!(
        alike[0].1.contains("names a project `Seeds` already"),
        "{alike:?}"
    );
}

#[test]
fn a_project_that_is_gone_or_a_name_that_was_taken_since_cant_be_accepted() {
    let kept = check(&[create("Seeds"), edit(Some("Web"), None)], &[site()]).unwrap();
    let edits = kept.iter().map(|i| match &i.what {
        What::Project(e) => (i, e),
        _ => unreachable!(),
    });
    let edits: Vec<_> = edits.collect();
    let folder = std::path::Path::new("/dev/seeds");
    let (item, new) = edits[0];
    assert!(
        new.review(item, &[site()], None)
            .unwrap_err()
            .contains("Choose a folder")
    );
    assert!(new.review(item, &[site()], Some(folder)).is_ok());
    let other = Project {
        id: Uuid::from_u128(3),
        name: "seeds".into(),
        ..site()
    };
    let why = new
        .review(item, &[site(), other], Some(folder))
        .unwrap_err();
    assert!(why.contains("`seeds`"), "{why}");
    let (item, change) = edits[1];
    assert!(change.review(item, &[], None).unwrap_err().contains("gone"));
}
