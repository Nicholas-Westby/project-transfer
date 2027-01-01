//! A proposed project in its sheet. Its user says which folder it gets, and
//! no Accept works before. The button that asks for one keeps the keyboard,
//! and the sheet names who can get at the files in it.

use super::chains::click;
use super::proposals::{settle, with};
use crate::ui_support::a11y::focused_name;
use crate::ui_support::proposals::new_project;
use crate::ui_support::shots::FixedPicker;
use crate::ui_support::{FakeBackend, SIZE, build};
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, UiState};
use project_transfer::model::Os;
use project_transfer::proposals::{Decision, ProjectEdit, What};
use project_transfer::ui::{App, Backend};
use std::sync::Arc;

type H = Harness<'static, App>;

/// The sheet of a proposed project, with what `set` changes of the seed.
fn sheet(set: impl FnOnce(&mut UiState)) -> (Arc<FakeBackend>, H) {
    let fake = with(|s| {
        new_project(s);
        set(s);
    });
    let mut h = build(fake.clone(), Box::new(FixedPicker), SIZE, 1., false);
    settle(&mut h);
    (fake, h)
}

fn accepts(h: &H) -> bool {
    !h.get_by_label("Accept").accesskit_node().is_disabled()
}

#[test]
fn creating_a_project_needs_a_local_choice_before_approval() {
    let (fake, mut h) = sheet(|_| {});
    h.get_by_label("Seeds to order");
    assert!(!accepts(&h));
    click(&mut h, "Choose project folder…");
    settle(&mut h);
    assert!(fake.actions().is_empty());
    click(&mut h, "Accept");
    let actions = fake.actions();
    let [Action::Proposal(d)] = &actions[..] else {
        panic!("{actions:?}")
    };
    let [
        (
            0,
            Decision::Project {
                shown,
                folder: Some(folder),
            },
        ),
    ] = &d.items[..]
    else {
        panic!("{d:?}")
    };
    assert!(!shown.is_empty());
    assert!(folder.ends_with("seed-catalog"));
}

/// The folder comes to show above the button, which is called something
/// else from then on.
#[test]
fn the_keyboard_stays_on_the_button_that_chose_a_folder() {
    let (_, mut h) = sheet(|_| {});
    h.get_by_label("Choose project folder…").focus();
    h.run_ok();
    for _ in 0..2 {
        h.key_press(Key::Enter);
        settle(&mut h);
        assert_eq!(focused_name(&h), "Choose another folder…");
    }
}

/// One that a project has already is told at the folder, and nothing is
/// accepted with it.
#[test]
fn a_folder_that_the_project_cannot_have_stops_accept() {
    let (_, mut h) = sheet(|s| {
        let item = &mut s.proposals[0].items[0];
        item.project = s.projects[0].id;
        item.what = What::Project(ProjectEdit {
            create: false,
            name: None,
            description: None,
            add_folder: true,
        });
        s.projects[0].folders[0].local_path = Some("/Users/jdoe/Dev/seed-catalog".into());
    });
    click(&mut h, "Choose project folder…");
    settle(&mut h);
    assert!(!accepts(&h));
}

/// What one of two projects with the same folder changes in it, both do. A
/// disk can take two spellings for one name, and has one folder for them.
#[test]
fn a_folder_that_another_project_has_is_told_however_it_is_spelled() {
    let told = |has: &str| {
        let (_, mut h) = sheet(|s| s.projects[0].folders[0].local_path = Some(has.into()));
        click(&mut h, "Choose project folder…");
        settle(&mut h);
        assert!(accepts(&h), "{has}");
        h.query_by_label_contains("Also used by").is_some()
    };
    assert!(told("/Users/jdoe/Dev/seed-catalog"));
    let one = Os::current().ignores_case();
    assert_eq!(told("/Users/jdoe/dev/Seed-Catalog"), one);
    assert!(!told("/Users/jdoe/Dev/seeds"));
}

#[test]
fn whoever_gets_at_the_folder_is_named() {
    let pulls = "Once you accept, Laptop Quiet Finch can copy the files in it from here.";
    let pushes = "Once you accept, Desktop Swift Heron can replace and delete the files in it.";
    let each = "Once you accept, Laptop Quiet Finch can copy the files in it from here, and \
                Desktop Swift Heron can replace and delete them.";
    let all = "Once you accept, Desktop Swift Heron and Laptop Quiet Finch can copy the files \
               in it from here, and replace and delete them.";
    // By computer, whether it may push here and pull from here.
    for (may, says) in [
        ([(false, false), (false, false)], None),
        ([(false, false), (false, true)], Some(pulls)),
        ([(true, false), (false, false)], Some(pushes)),
        ([(true, false), (false, true)], Some(each)),
        ([(true, true), (true, true)], Some(all)),
    ] {
        let (_, h) = sheet(|s| {
            for (v, (push, pull)) in s.peers.iter_mut().zip(may) {
                v.peer.allows.may_push_to_me = push;
                v.peer.allows.may_pull_from_me = pull;
            }
        });
        let shown = h.query_by_label_contains("Once you accept");
        assert_eq!(shown.is_some(), says.is_some(), "{may:?}");
        if let Some(says) = says {
            h.get_by_label(says);
        }
    }
}

/// Accepted beside the folder, Push files of the same proposal covers it as
/// well, whatever that computer may do otherwise.
#[test]
fn a_computer_that_asks_for_push_files_too_is_named() {
    let (fake, h) = sheet(|s| {
        let garden = s.projects[0].id;
        for v in &mut s.peers {
            v.peer.allows = Default::default();
        }
        let items = &mut s.proposals[0].items;
        items[0].project = garden;
        items[0].what = What::Project(ProjectEdit {
            create: false,
            name: None,
            description: None,
            add_folder: true,
        });
        let mut push = items[0].clone();
        push.what = What::PushFiles;
        items.push(push);
    });
    let from = fake.snapshot().proposals[0].from_name.clone();
    let says = format!("Once you accept, {from} can replace and delete the files in it.");
    h.get_by_label(&says);
}
