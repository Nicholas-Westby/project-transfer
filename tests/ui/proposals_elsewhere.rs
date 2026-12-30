//! A proposed chain with commands of other projects in its sheet: whose
//! each one is, where it runs, and who can change files there.

use super::chains::click;
use crate::chain_support::step;
use crate::ui_support::elsewhere::{FORMAT, TOOLS, of_tools, proposed, proposed_change};
use crate::ui_support::remote::DESKTOP;
use crate::ui_support::{FakeBackend, ui_harness};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, UiState};
use project_transfer::model::Project;
use project_transfer::proposals::{Decision, State, shown};
use project_transfer::remote_commands::push_files;
use project_transfer::ui::{App, Backend};
use std::sync::Arc;

type Window = Harness<'static, App>;

fn settled(h: &mut Window) {
    h.run_steps(5);
    h.run_ok();
}

/// The window with a proposal that has shown for a second, so that Accept
/// takes a click.
fn with(set: impl FnOnce(&mut UiState)) -> (Arc<FakeBackend>, Window) {
    let fake = FakeBackend::seeded();
    fake.update(set);
    let mut h = ui_harness(fake.clone());
    settled(&mut h);
    (fake, h)
}

fn shows(h: &Window, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

/// Below which of `texts` each next one stands.
fn in_order(h: &Window, texts: &[&str]) {
    let top = |text: &&str| {
        let mut all = h.query_all_by_label_contains(text);
        let first = all.next().unwrap_or_else(|| panic!("missing {text}"));
        first.rect().top()
    };
    let tops: Vec<f32> = texts.iter().map(top).collect();
    assert!(tops.is_sorted(), "{texts:?} at {tops:?}");
}

fn tools(s: &mut UiState) -> &mut Project {
    let mut all = s.projects.iter_mut();
    all.find(|p| p.id == TOOLS).unwrap()
}

#[test]
fn a_new_chain_says_whose_each_step_is_and_where_it_runs() {
    let (fake, mut h) = with(proposed);
    click(
        &mut h,
        "2. New chain: Release in garden-planner, Unreviewed",
    );
    settled(&mut h);
    in_order(
        &h,
        &[
            "Step 1: Format · shared-tools",
            "Runs in: /Users/jdoe/Dev/shared-tools",
            "prettier --write",
            "Step 2: Check licences · shared-tools",
            "reuse --root",
            "Step 3: Build",
            "cargo build --release",
            "The other steps run in: /Users/jdoe/Dev/garden-planner/app",
        ],
    );
    assert!(shows(
        &h,
        "Desktop Swift Heron will be able to run 2 commands you haven't shared with it: Format · \
         shared-tools and Build. They are part of this chain"
    ));
    assert!(shows(
        &h,
        "This chain runs Check licences · shared-tools. Accept that one first, or accept all \
         together."
    ));
    // All of it goes with the two at once, as they showed.
    let s = fake.snapshot();
    let hash = |at| shown(&s.proposals[0], at, &s.projects, &[]).unwrap().hash;
    let both = [0, 1].map(|at| (at, Decision::Accept { shown: hash(at) }));
    click(&mut h, "Accept all");
    let actions = fake.actions();
    let Some(Action::Proposal(d)) = actions.last() else {
        panic!("{actions:?}")
    };
    assert_eq!(d.items, both);

    // A step whose project has no folder here can't run, which it says.
    fake.update(|s| tools(s).folders[0].local_path = None);
    settled(&mut h);
    assert!(shows(
        &h,
        "Runs in: shared-tools's main folder, which has no place on this computer yet."
    ));
    // Nor can the chain be accepted without the project.
    fake.update(|s| s.projects.retain(|p| p.id != TOOLS));
    fake.update(|s| s.proposals[0].items[0].state = State::Rejected);
    settled(&mut h);
    assert!(shows(
        &h,
        "The project of step 1 is no longer on this computer, so the chain can't be accepted."
    ));
}

/// What a script does is as fixed as the files it uses, whichever project
/// they are of.
#[test]
fn the_sheet_says_who_can_change_files_where_a_step_runs() {
    let laptop = "A ticked computer can also use Push files in shared-tools. It can change \
                  scripts that this chain runs there for it.";
    let desktop = "Desktop Swift Heron can also use Push files for a project here.";
    let (fake, mut h) = with(proposed_change);
    let added = "Step, if all earlier steps passed: Announce";
    assert!(shows(&h, added) && shows(&h, "In the project: shared-tools"));
    assert!(shows(&h, laptop) && !shows(&h, desktop));
    // The computer that proposes it is named before any item, though the
    // one item is for another project.
    fake.update(|s| {
        let push = tools(s).commands.last_mut().unwrap();
        *push = push_files(&[DESKTOP], 0);
    });
    settled(&mut h);
    assert!(shows(&h, desktop) && !shows(&h, laptop));

    // Where the chain ran there already, the others are told nothing new.
    let (_, h) = with(|s| {
        proposed_change(s);
        let c = s.projects[0].commands[0].chain.as_mut().unwrap();
        c.steps.insert(0, step(of_tools(FORMAT)));
    });
    assert!(shows(&h, added) && !shows(&h, laptop));
}
