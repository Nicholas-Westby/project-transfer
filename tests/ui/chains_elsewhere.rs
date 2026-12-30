//! A chain with commands of other projects in the window: every place that
//! shows a step says whose it is and where it runs, and what happens to
//! that project or its commands says which chains it reaches.

use crate::ui_support::a11y::{name, nodes};
use crate::ui_support::elsewhere::{offered, with_gone, with_long_names, with_release};
use crate::ui_support::remote::LAPTOP;
use crate::ui_support::{FakeBackend, ui_harness};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::UiState;
use project_transfer::remote_commands::push_files;
use project_transfer::ui::App;
use std::sync::Arc;

type Window = Harness<'static, App>;

fn window(with: impl FnOnce(&mut UiState)) -> (Arc<FakeBackend>, Window) {
    let fake = FakeBackend::seeded();
    fake.update(with);
    (fake.clone(), ui_harness(fake))
}

fn click(h: &mut Window, name: &str) {
    h.get_all_by_label(name)
        .last()
        .unwrap_or_else(|| panic!("missing {name}"))
        .click_accesskit();
    h.run_ok();
}

fn count(h: &Window, text: &str) -> usize {
    h.query_all_by_label(text).count()
}

fn says(h: &Window, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

#[test]
fn the_sheet_that_runs_it_says_where_each_such_step_runs() {
    let (fake, mut h) = window(|s| with_release(s, &[]));
    click(&mut h, "Run Release");
    assert!(says(&h, "/Users/jdoe/Dev/garden-planner/app"));
    assert!(says(&h, "Format · shared-tools"));
    assert!(says(&h, "Announce · shared-tools"));
    assert_eq!(count(&h, "Runs in /Users/jdoe/Dev/shared-tools"), 2);
    // Its folder moves while the sheet is open.
    fake.update(|s| {
        let tools = s.projects.last_mut().unwrap();
        tools.folders[0].local_path = Some("/Users/jdoe/Dev/elsewhere".into());
    });
    h.run_ok();
    assert!(says(&h, "changed while this was open"));
    click(&mut h, "Review changes");
    assert_eq!(count(&h, "Runs in /Users/jdoe/Dev/elsewhere"), 2);
    assert!(fake.actions().is_empty());
}

#[test]
fn a_project_without_a_folder_is_asked_for_one_before_anything_runs() {
    let (fake, mut h) = window(|s| {
        with_release(s, &[]);
        s.projects.last_mut().unwrap().folders[0].local_path = None;
    });
    click(&mut h, "Run Release");
    assert!(says(
        &h,
        "Step 1 runs in the project shared-tools, whose primary folder has no place on this \
         computer yet."
    ));
    assert_eq!(count(&h, "Choose primary folder…"), 1);
    assert_eq!(count(&h, "Run chain"), 0);
    assert!(fake.actions().is_empty());
}

#[test]
fn one_on_another_computer_says_whose_folder_it_runs_in() {
    let (_, mut h) = window(offered);
    click(&mut h, "Run Release");
    assert!(says(&h, "Format · shared-tools"));
    assert_eq!(count(&h, "Runs in the primary folder of shared-tools"), 2);
    assert!(!says(&h, "/Users/jdoe/Dev/shared-tools"), "no path is told");
}

#[test]
fn a_step_that_is_gone_says_so_and_keeps_the_chain_from_being_saved() {
    let (_, mut h) = window(with_gone);
    click(&mut h, "Edit Release");
    assert_eq!(count(&h, "Missing command for step 1"), 1);
    assert_eq!(count(&h, "Missing command · shared-tools for step 3.3"), 1);
    assert!(says(
        &h,
        "The project of step 1 is no longer on this computer."
    ));
    let save = h.get_by_label("Save chain");
    assert!(save.accesskit_node().is_disabled());
    click(&mut h, "Remove step 1");
    // The step it waited for is gone, so the others moved up.
    assert!(says(
        &h,
        "The command of step 2.3 is gone from the project shared-tools."
    ));
}

/// Of two long names each keeps a part in sight, and the whole of both is
/// what a screen reader hears.
#[test]
fn long_names_still_say_whose_a_step_is() {
    let (_, mut h) = window(with_long_names);
    click(&mut h, "Edit Release");
    let whole = "Format every source file, page and drawing that changed since the last release \
                 · shared-tools-and-scripts-for-every-repository-of-the-allotment for step 1";
    let step = h.get_by_label(whole);
    step.hover();
    h.run_steps(60);
    assert!(says(&h, "Runs in /Users/jdoe/Dev/shared-tools"));
    let sheet = h.get_by_label("Remove step 1").rect();
    assert!(h.get_by_label(whole).rect().right() < sheet.left());
}

#[test]
fn sharing_it_says_that_such_steps_stay_where_they_are() {
    let (_, mut h) = window(|s| with_release(s, &[]));
    click(&mut h, "Edit Release");
    click(&mut h, "Share with other projects");
    let stays = "Steps from other projects still run in those projects.";
    assert!(says(&h, stays));
    // Not of a chain that has none.
    click(&mut h, "Remove step 1");
    click(&mut h, "Remove step 2.3");
    assert!(says(&h, "Sharing links the steps") && !says(&h, stays));
}

#[test]
fn deleting_a_project_says_which_chains_of_others_it_stops() {
    let (_, mut h) = window(|s| with_release(s, &[]));
    click(&mut h, "shared-tools");
    click(&mut h, "Delete project");
    assert!(says(
        &h,
        "The chain Release in garden-planner runs commands of this project, and won't run until \
         you edit it"
    ));
    click(&mut h, "Cancel");
    // Its own chains go with it.
    click(&mut h, "garden-planner");
    click(&mut h, "Delete project");
    assert!(says(&h, "Project Transfer forgets this project"));
    assert!(!says(&h, "commands of this project"));
}

#[test]
fn deleting_or_editing_a_command_names_the_chain_and_its_project() {
    let (_, mut h) = window(|s| with_release(s, &[LAPTOP]));
    click(&mut h, "shared-tools");
    click(&mut h, "Delete Format");
    assert!(says(&h, "The chain Release in garden-planner uses it"));
    click(&mut h, "Cancel");
    click(&mut h, "Edit Format");
    assert!(says(
        &h,
        "The chain Release in garden-planner, which Laptop Quiet Finch can run on this \
         computer, uses this command."
    ));
    click(&mut h, "Cancel");
    // One that no chain uses says nothing of any.
    click(&mut h, "Delete Check links");
    assert!(!says(&h, "Release"));
}

/// What the editor of `Release`, which the laptop may run, says once
/// `with` has let it do more.
fn editor_says(with: impl FnOnce(&mut UiState)) -> String {
    let (_, mut h) = window(|s| {
        with_release(s, &[LAPTOP]);
        with(s);
    });
    click(&mut h, "Edit Release");
    let said: Vec<String> = nodes(&h).iter().map(name).collect();
    said.join("\n")
}

/// A computer that may push into the other project can change what the
/// chain runs there, be it as any other project's or by Push files.
#[test]
fn who_may_push_into_the_other_project_is_told_of_where_the_chain_is_shared() {
    let lets = "Laptop Quiet Finch will be able to run 5 commands you haven't shared with it: \
                Format · shared-tools, ";
    let by_permission = "Laptop Quiet Finch may push to this computer, so it can change the \
                         files of this project and of shared-tools and, through them, what \
                         this chain does.";
    let by_push_files = "A ticked computer can also use Push files in shared-tools. It can \
                         change scripts that this chain runs there for it.";
    for (permission, files) in [(false, false), (true, false), (false, true)] {
        let said = editor_says(|s| {
            let laptop = s.peers.iter_mut().find(|p| p.peer.id == LAPTOP).unwrap();
            laptop.peer.allows.may_push_to_me = permission;
            let tools = s.projects.last_mut().unwrap();
            tools
                .commands
                .extend(files.then(|| push_files(&[LAPTOP], 0)));
        });
        let of = [lets, by_permission, by_push_files].map(|text| said.contains(text));
        assert_eq!(of, [true, permission, files], "{said}");
    }
}

#[test]
fn the_row_of_a_chain_lists_whose_its_steps_are() {
    let (_, mut h) = window(offered);
    h.get_by_label("5 steps  ·  1 group").hover();
    h.run_steps(60);
    assert!(says(&h, "1  Format · shared-tools"));
}
