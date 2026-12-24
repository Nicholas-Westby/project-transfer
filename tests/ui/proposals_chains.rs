//! Proposed chains in their sheet: every step with its text in full, what
//! accepting one lets which computer run, and a chain that needs a command
//! of the same proposal, which is accepted before it.

use super::chains::click;
use crate::ui_support::chains::{
    CHECK_LINE, DEPLOY, RELEASE, proposed, proposed_change, proposed_deletion,
};
use crate::ui_support::remote::LAPTOP;
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, UiState};
use project_transfer::proposals::{Decision, State, What, shown};
use project_transfer::ui::{App, Backend};
use std::sync::Arc;

type Window = Harness<'static, App>;

/// The window with a proposal that has shown for a second, so that Accept
/// takes a click.
fn with(set: impl FnOnce(&mut UiState)) -> (Arc<FakeBackend>, Window) {
    let fake = FakeBackend::seeded();
    fake.update(set);
    let mut h = ui_harness(fake.clone());
    settled(&mut h);
    (fake, h)
}

fn settled(h: &mut Window) {
    h.run_steps(5);
    h.run_ok();
}

fn shows(h: &Window, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

fn off(h: &Window, name: &str) -> bool {
    let button = h.get_by_role_and_label(Role::Button, name);
    button.accesskit_node().is_disabled()
}

/// What the window sent of each item, by its place.
fn decided(fake: &FakeBackend) -> Vec<(usize, Decision)> {
    let actions = fake.actions();
    let Some(Action::Proposal(d)) = actions.last() else {
        panic!("{actions:?}")
    };
    d.items.clone()
}

fn hash(fake: &FakeBackend, at: usize) -> String {
    let s = fake.snapshot();
    shown(&s.proposals[0], at, &s.projects, &[]).unwrap().hash
}

#[test]
fn a_new_chain_shows_every_step_and_what_else_it_lets_run() {
    let (_, mut h) = with(proposed);
    click(
        &mut h,
        "2. New chain: Release in garden-planner, Unreviewed",
    );
    assert!(shows(&h, "proposes 1 new command and 1 new chain"));
    h.get_by_label("New chain: Release in garden-planner");
    for text in [
        "Step 1: Test",
        "cargo test --workspace",
        "If all earlier steps passed",
        "Step 2.2: Deploy",
        "./scripts/deploy.sh --env \"$INPUT_ENV\"",
        "Step 3: Smoke test",
        "Until it passes, up to 5 times, 30 seconds apart",
        "Runs for: Desktop Swift Heron",
    ] {
        assert!(shows(&h, text), "{text}");
    }
    // Not `Smoke test`: accepting that lets it run by itself.
    assert!(shows(
        &h,
        "Desktop Swift Heron will be able to run 3 commands you haven't shared with it: Test, \
         Build and Deploy. They are part of this chain"
    ));
}

/// A step that comes too soon ends the chain, so whoever accepts one reads
/// of the limit at that step, also inside a group.
#[test]
fn a_step_says_that_its_command_has_a_rate_limit() {
    let (_, mut h) = with(|s| {
        proposed(s);
        let deploy = { s.projects[0].commands.iter_mut() }.find(|c| c.id == DEPLOY);
        deploy.unwrap().minimum_s = std::num::NonZeroU32::new(30);
    });
    click(
        &mut h,
        "2. New chain: Release in garden-planner, Unreviewed",
    );
    let top = |text: &str| h.get_by_label_contains(text).rect().top();
    let at = top("Rate limit · Once every 30 seconds. Trying sooner ends the chain.");
    assert!(top("Step 2.2: Deploy") < at && at < top("Step 3: Smoke test"));
}

/// Its own Accept would come to nothing, so it is off and says why. Accept
/// all takes the two in their order.
#[test]
fn a_chain_waits_for_the_command_it_needs_unless_all_are_accepted() {
    let (fake, mut h) = with(proposed);
    click(
        &mut h,
        "2. New chain: Release in garden-planner, Unreviewed",
    );
    settled(&mut h);
    let accept = "Accept Release in garden-planner";
    assert!(off(&h, accept));
    assert!(shows(
        &h,
        "This chain runs Smoke test. Accept that one first, or accept all together."
    ));
    let both = vec![
        (
            0,
            Decision::Accept {
                shown: hash(&fake, 0),
            },
        ),
        (
            1,
            Decision::Accept {
                shown: hash(&fake, 1),
            },
        ),
    ];
    click(&mut h, "Accept all");
    assert_eq!(decided(&fake), both);

    // Accepted, the command is there, and the chain can follow.
    let made = DEPLOY;
    fake.update(|s| s.proposals[0].items[0].state = State::Accepted { command: made });
    settled(&mut h);
    assert!(!shows(&h, "Accept that one first"));
    // It is the only one left, so the button at the end accepts it.
    assert!(!off(&h, "Accept"));

    // Rejected, the chain can't be accepted any more.
    fake.update(|s| s.proposals[0].items[0].state = State::Rejected);
    settled(&mut h);
    assert!(off(&h, "Accept"));
    assert!(shows(
        &h,
        "which you rejected, so the chain can't be accepted"
    ));
}

#[test]
fn withdrawing_a_chain_turns_off_accept_for_a_pending_change() {
    let (fake, mut h) = with(|s| proposed_change(s, &[LAPTOP]));
    assert!(!off(&h, "Accept"));
    fake.update(|s| s.projects[0].commands[0].remote = None);
    settled(&mut h);
    assert!(off(&h, "Accept"));
    assert!(shows(&h, "no longer offered"));
    assert!(!off(&h, "Reject"));
}

#[test]
fn a_change_to_a_chain_shows_what_it_does_to_the_steps() {
    let (fake, mut h) = with(|s| proposed_change(s, &[LAPTOP]));
    for text in [
        "Steps: changed, 5 steps and 2 groups before, 4 steps and 2 groups after",
        "Every step as it would be",
        "Step 2.3.1: Is it up",
        CHECK_LINE,
        "It also runs for Laptop Quiet Finch. If you accept, it runs as changed for that \
         computer too.",
    ] {
        assert!(shows(&h, text), "{text}");
    }
    // It runs nothing new for either of them.
    assert!(!shows(&h, "will be able to run"));
    let want = vec![(
        0,
        Decision::Accept {
            shown: hash(&fake, 0),
        },
    )];
    click(&mut h, "Accept");
    assert_eq!(decided(&fake), want);
}

#[test]
fn a_change_that_puts_a_command_in_names_only_that_one() {
    let (_, h) = with(|s| {
        proposed_change(s, &[LAPTOP]);
        // As if it had no rolling back yet, and the change put it in.
        let c = s.projects[0].commands[0].chain.as_mut().unwrap();
        let back = c.steps.pop().unwrap();
        let What::ChangeChain(change) = &mut s.proposals[0].items[0].what else {
            unreachable!()
        };
        let back = project_transfer::chain::Chain { steps: vec![back] };
        let back = back
            .map(|_, id| Ok::<_, ()>(project_transfer::proposals::Runs::Command(*id)))
            .unwrap();
        change.steps.as_mut().unwrap().steps.extend(back.steps);
    });
    assert!(shows(
        &h,
        "Desktop Swift Heron and Laptop Quiet Finch will be able to run a command you haven't \
         shared with them: Roll back. It is part of this chain"
    ));
}

#[test]
fn deleting_a_chain_says_that_its_commands_stay() {
    let (fake, mut h) = with(proposed_deletion);
    for text in [
        "Chain to delete: Release",
        "Its steps now",
        "Loses access: Desktop Swift Heron",
        "This deletes the chain for everyone. The commands it runs stay.",
    ] {
        assert!(shows(&h, text), "{text}");
    }
    let want = vec![(
        0,
        Decision::Accept {
            shown: hash(&fake, 0),
        },
    )];
    click(&mut h, "Delete chain");
    assert_eq!(decided(&fake), want);
    // The chain changed since: what was shown is not what would go.
    fake.update(|s| {
        let all = &mut s.projects[0].commands;
        all.iter_mut()
            .find(|c| c.id == RELEASE)
            .unwrap()
            .updated_at_ms += 1;
    });
    assert_ne!(
        vec![(
            0,
            Decision::Accept {
                shown: hash(&fake, 0)
            }
        )],
        want
    );
}
