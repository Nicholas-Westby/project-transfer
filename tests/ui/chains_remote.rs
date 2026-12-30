//! Chains and other computers: what ticking one lets it run is said where
//! it is ticked and where a step is added, a changed command holds its
//! chains back, and a chain of another computer asks for its values.

use crate::chain_support::{chain, on, step};
use crate::ui_support::chains::{
    BUILD, DEPLOY, RELEASE, offered, with_commands, with_plain, with_release,
};
use crate::ui_support::remote::{DEPS, DESKTOP, LAPTOP, kept_for};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::chain::{self, When};
use project_transfer::core::{Action, UiState};
use project_transfer::protocol::RunOf;
use project_transfer::ui::{App, Backend};
use std::sync::Arc;

type Window = Harness<'static, App>;

fn with(set: impl FnOnce(&mut UiState)) -> (Arc<FakeBackend>, Window) {
    let fake = FakeBackend::seeded();
    fake.update(set);
    let h = ui_harness(fake.clone());
    (fake, h)
}

fn click(h: &mut Window, name: &str) {
    super::chains::click(h, name);
}

fn shows(h: &Window, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

fn enter(h: &mut Window, field: &str, text: &str) {
    super::chains::enter(h, field, text);
}

fn holds(h: &Window, field: &str) -> String {
    let f = h.get_by_role_and_label(Role::TextInput, field);
    f.accesskit_node().value().unwrap_or_default()
}

const DEPS_ONLY: &str = "Laptop Quiet Finch will be able to run a command you haven't shared with \
    it: Fetch dependencies. It is part of this chain, so it runs on this computer whenever Laptop \
    Quiet Finch starts the chain, without asking you. Laptop Quiet Finch still can't run it \
    separately.";

/// Only what the computer can't run already: a command shared with it is
/// no news, and nor is one nobody is ticked for.
#[test]
fn ticking_a_computer_says_what_else_the_chain_lets_it_run() {
    let (fake, mut h) = with(|s| {
        with_plain(s);
        crate::ui_support::remote::kept_too(s, &[LAPTOP]);
    });
    click(&mut h, "Edit Prepare workspace");
    assert!(!shows(&h, "will be able to run"));
    click(&mut h, "Laptop Quiet Finch");
    assert!(shows(&h, DEPS_ONLY), "names only the one it can't run");
    assert!(shows(&h, "what this chain does"), "it may push too");
    // It is no bar: the chain is saved with everything in it.
    click(&mut h, "Save chain");
    let actions = fake.actions();
    let [Action::SaveChain(edit)] = &actions[..] else {
        panic!("{actions:?}")
    };
    assert_eq!((edit.id, &edit.computers), (Some(RELEASE), &vec![LAPTOP]));

    // Ticked for that one by itself as well, there is nothing left to say.
    let (_, mut h) = with(|s| {
        with_plain(s);
        crate::ui_support::remote::kept_too(s, &[LAPTOP]);
        kept_for(s, &[LAPTOP]);
    });
    click(&mut h, "Edit Prepare workspace");
    click(&mut h, "Laptop Quiet Finch");
    assert!(!shows(&h, "will be able to run"));
}

/// The box that says it for the whole chain can be far below the step.
#[test]
fn a_step_added_to_a_chain_others_run_says_so_where_it_is_added() {
    let (_, mut h) = with(|s| {
        with_release(s, &[LAPTOP]);
        let c = s.projects[0].commands[0].chain.as_mut().unwrap();
        c.steps.truncate(1);
    });
    click(&mut h, "Edit Release");
    assert!(!shows(&h, "New for"), "what it ran before is not news");
    click(&mut h, "+ Add step for the chain");
    click(&mut h, "Deploy");
    let new = "New for Laptop Quiet Finch: the chain will run Deploy for it, which you haven't \
               shared with it.";
    assert!(shows(&h, new));
    click(&mut h, "Laptop Quiet Finch");
    assert!(!shows(&h, "New for"), "nobody runs it any more");
}

/// Its text came from another computer, so nobody here has read it: the
/// sheet shows it, and saving allows it.
#[test]
fn a_chain_held_back_shows_the_text_that_changed_and_saving_lets_it_run() {
    let beta = "cargo build --release --features beta";
    let (fake, mut h) = with(|s| {
        with_release(s, &[LAPTOP]);
        let all = &mut s.projects[0].commands;
        all.iter_mut().find(|c| c.id == BUILD).unwrap().line = beta.into();
    });
    assert!(shows(&h, "Remote runs paused, Release"));
    click(&mut h, "Edit Release");
    assert!(shows(&h, "Build changed since you last saved it"));
    h.get_all_by_label(beta).next().expect("its text in full");
    click(&mut h, "Save chain");
    let actions = fake.actions();
    let [Action::SaveChain(edit)] = &actions[..] else {
        panic!("{actions:?}")
    };
    let all = &fake.snapshot().projects;
    assert_eq!(edit.seen, edit.steps.texts(all, &all[0]));
}

#[test]
fn a_commands_editor_and_its_deletion_name_the_chains_it_is_in() {
    let (_, mut h) = with(|s| with_release(s, &[LAPTOP]));
    click(&mut h, "Edit Deploy");
    let reaches = "The chain Release, which Laptop Quiet Finch can run on this computer, uses \
                   this command. Once this is saved, it runs the new text.";
    assert!(shows(&h, reaches));
    click(&mut h, "Cancel");
    click(&mut h, "Delete Deploy");
    let breaks = "The chain Release uses it, and won't run until you edit the chain to replace or \
                  remove that step.";
    assert!(shows(&h, breaks));
    click(&mut h, "Cancel");
    // A command in no chain says nothing of any.
    click(&mut h, "Edit Install git hooks");
    assert!(!shows(&h, "uses this command"));
}

#[test]
fn a_chain_of_another_computer_without_inputs_runs_at_once() {
    let (fake, mut h) = with(offered);
    let stamp = {
        let s = fake.snapshot();
        s.remote_commands[&DESKTOP][1].chain.clone().unwrap().stamp
    };
    click(&mut h, "Run Nightly");
    let actions = fake.actions();
    let [Action::RunRemote { peer, run, files }] = &actions[..] else {
        panic!("{actions:?}")
    };
    assert_eq!((*peer, files.len()), (DESKTOP, 0));
    assert_eq!(
        run.chain.as_ref(),
        Some(&stamp),
        "as this computer knows it"
    );
}

/// One box for each step that asks, since two may want different values.
/// What is typed for the first goes into the rest until they have one of
/// their own.
#[test]
fn a_chain_asks_for_each_steps_values_and_fills_in_the_same_one() {
    let (fake, mut h) = with(offered);
    click(&mut h, "Run Release");
    for text in [
        "cargo test --workspace",
        "If any earlier step or group failed",
    ] {
        assert!(shows(&h, text), "{text}");
    }
    let (deploy, back) = ("Env of step 2.2", "Env of step 3");
    enter(&mut h, deploy, "stag ing");
    assert_eq!(holds(&h, back), "stag ing");
    // No box complains while it is being typed, in whichever box.
    assert!(!shows(&h, "Must be"), "half a value");
    h.get_by_role_and_label(Role::TextInput, back).focus();
    h.run_ok();
    assert!(shows(&h, "Must be"), "the first was left as it is");
    enter(&mut h, deploy, "staging");
    assert_eq!(holds(&h, back), "staging");
    enter(&mut h, back, "backup");
    enter(&mut h, deploy, "staging-2");
    assert_eq!(holds(&h, back), "backup", "it has its own now");
    click(&mut h, "Run Release");
    let s = fake.snapshot();
    let c = &s.remote_commands[&DESKTOP][0];
    let inputs = [("2.2.INPUT_ENV", "staging-2"), ("3.INPUT_ENV", "backup")];
    let want = Action::RunRemote {
        peer: DESKTOP,
        run: RunOf {
            project: c.project,
            command: RELEASE,
            chain: c.chain.as_ref().map(|o| o.stamp.clone()),
            inputs: inputs.map(|(k, v)| (k.into(), v.into())).into(),
        },
        files: Vec::new(),
    };
    assert_eq!(fake.actions().last(), Some(&want));
}

#[test]
fn an_override_stays_independent_when_the_values_coincide_again() {
    let (_, mut h) = with(offered);
    click(&mut h, "Run Release");
    let (deploy, back) = ("Env of step 2.2", "Env of step 3");
    enter(&mut h, deploy, "dev");
    let link = "Env follows step 2.2 until you change it here.";
    assert!(shows(&h, link));
    enter(&mut h, back, "backup");
    assert!(!shows(&h, link));
    enter(&mut h, deploy, "backup");
    enter(&mut h, deploy, "staging");
    assert_eq!(holds(&h, back), "backup");
}

#[test]
fn a_paused_chain_shows_the_input_rule_that_changed() {
    let (_, mut h) = with(|s| {
        with_release(s, &[LAPTOP]);
        let all = &mut s.projects[0].commands;
        let deploy = all.iter_mut().find(|c| c.id == DEPLOY).unwrap();
        deploy.input_types.clear();
    });
    click(&mut h, "Edit Release");
    assert!(shows(&h, "Deploy changed since you last saved it"));
    assert!(shows(&h, "INPUT_ENV: Any text"));
}

/// What is typed is for the steps as they were.
#[test]
fn a_chain_that_changes_while_its_values_are_typed_asks_again() {
    let (fake, mut h) = with(offered);
    click(&mut h, "Run Release");
    enter(&mut h, "Env of step 3", "staging");
    fake.update(|s| {
        let mut there = s.clone();
        with_commands(&mut there);
        let p = &there.projects[0];
        let now = chain([on(When::Always, step(DEPLOY)), step(DEPS)]);
        let list = s.remote_commands.get_mut(&DESKTOP).unwrap();
        list[0].chain = Some(chain::Chain::outline(&now, &[], p).unwrap());
    });
    h.run_ok();
    assert!(shows(&h, "changed"));
    assert_eq!(holds(&h, "Env of step 1"), "");
    assert!(fake.actions().is_empty());
}
