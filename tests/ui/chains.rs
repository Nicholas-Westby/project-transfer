//! Chains in the window: one made in the editor, with steps in and out of
//! groups, conditions that say what they mean and steps that run again,
//! then looked over before it runs.

use crate::chain_support::{again, chain, group, on, step};
use crate::ui_support::remote::{DEPS, HOOKS};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::chain::{Args, Chain, Until, When};
use project_transfer::core::{Action, ChainEdit};
use project_transfer::ui::{App, Backend};
use std::sync::Arc;

type Window = Harness<'static, App>;

/// The last one called `name`: what a sheet over the window shows.
pub fn click(h: &mut Window, name: &str) {
    h.get_all_by_label(name)
        .last()
        .unwrap_or_else(|| panic!("missing {name}"))
        .click_accesskit();
    h.run_ok();
}

fn shows(h: &Window, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

/// Types `text` into `field`, in place of what it holds.
pub fn enter(h: &mut Window, field: &str, text: &str) {
    let f = h.get_by_role_and_label(Role::TextInput, field);
    f.focus();
    h.run_ok();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    let f = h.get_by_role_and_label(Role::TextInput, field);
    f.type_text(text);
    h.run_ok();
}

/// The window with the sheet for a new chain, named `name`.
fn new_chain(name: &str) -> (Arc<FakeBackend>, Window) {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Add command");
    click(&mut h, "Chain");
    enter(&mut h, "Chain name", name);
    (fake, h)
}

fn add(h: &mut Window, place: &str, command: &str) {
    click(h, &format!("+ Add step for {place}"));
    click(h, command);
}

/// What Add chain asked to save.
fn saved(fake: &FakeBackend) -> ChainEdit {
    let actions = fake.actions();
    let [Action::SaveChain(edit)] = &actions[..] else {
        panic!("{actions:?}")
    };
    (**edit).clone()
}

#[test]
fn a_chain_is_made_of_steps_groups_and_groups_in_them() {
    let (fake, mut h) = new_chain("Prepare workspace");
    // Escape with something typed closes nothing.
    h.key_press(egui::Key::Escape);
    h.run_ok();
    add(&mut h, "the chain", "Install git hooks");
    click(&mut h, "+ Add group for the chain");
    enter(&mut h, "Name of group 2", "Dependencies");
    add(&mut h, "group 2", "Fetch dependencies");
    click(&mut h, "+ Add group for group 2");
    add(&mut h, "group 2.2", "Fetch dependencies");
    add(&mut h, "the chain", "Install git hooks");
    assert!(shows(&h, "4 steps  ·  2 groups"));
    click(&mut h, "Add chain");
    let edit = saved(&fake);
    let p = &fake.snapshot().projects[0];
    assert_eq!(
        (edit.project, edit.id, edit.name.as_str()),
        (p.id, None, "Prepare workspace")
    );
    let want = chain([
        on(When::Always, step(HOOKS)),
        group(
            "Dependencies",
            [
                on(When::Always, step(DEPS)),
                group("", [on(When::Always, step(DEPS))]),
            ],
        ),
        step(HOOKS),
    ]);
    assert_eq!(edit.steps, want);
    assert!(edit.computers.is_empty());
    assert_eq!(
        edit.seen,
        want.texts(&fake.snapshot().projects, p),
        "what the sheet showed of each command"
    );
}

/// Each says what it looks at, so nobody has to work out which steps
/// "all passed" meant; the menu says what each of the others would do.
#[test]
fn a_condition_reads_as_a_sentence_and_its_menu_explains_each() {
    let (fake, mut h) = new_chain("Prepare");
    for _ in 0..3 {
        add(&mut h, "the chain", "Fetch dependencies");
    }
    assert!(shows(&h, "If all earlier steps passed for step 2"));
    click(&mut h, "If all earlier steps passed for step 3");
    for (option, note) in [
        (
            "If the last step passed",
            "also runs after a failure that was put right",
        ),
        ("If the last step failed", "Runs right after a failure"),
        ("If any earlier step failed", "such as to clean up"),
        ("Always", "Runs whatever happened before it."),
    ] {
        assert!(shows(&h, option), "{option}");
        assert!(shows(&h, note), "{note}");
    }
    click(&mut h, "If any earlier step failed");
    click(&mut h, "Add chain");
    let steps = saved(&fake).steps;
    let whens: Vec<When> = steps.steps.iter().map(|i| i.when()).collect();
    assert_eq!(whens, [When::Always, When::AllPassed, When::AnyFailed]);
}

#[test]
fn a_step_or_a_group_runs_again_within_limits() {
    let (fake, mut h) = new_chain("Prepare");
    add(&mut h, "the chain", "Fetch dependencies");
    click(&mut h, "Runs once for step 1");
    assert!(shows(&h, "Only the last try counts."));
    click(&mut h, "Until it passes");
    enter(&mut h, "Seconds apart for step 1", "15");
    enter(&mut h, "Times for step 1", "1");
    assert!(shows(&h, "Choose from 2 to 1,000 times."));
    assert!(h.get_by_label("Add chain").accesskit_node().is_disabled());
    enter(&mut h, "Times for step 1", "4");
    assert!(!shows(&h, "Choose from"));
    click(&mut h, "+ Add group for the chain");
    add(&mut h, "group 2", "Install git hooks");
    click(&mut h, "Runs once for group 2");
    click(&mut h, "Several times");
    enter(&mut h, "Times for group 2", "3");
    click(&mut h, "Add chain");
    let want = chain([
        on(When::Always, again(Until::Passes, 4, 15, step(DEPS))),
        again(
            Until::Count,
            3,
            0,
            group("", [on(When::Always, step(HOOKS))]),
        ),
    ]);
    assert_eq!(saved(&fake).steps, want);
}

#[test]
fn a_bad_repeat_never_becomes_a_different_number_of_runs() {
    let (fake, mut h) = new_chain("Prepare");
    add(&mut h, "the chain", "Fetch dependencies");
    click(&mut h, "Runs once for step 1");
    click(&mut h, "Several times");
    let off = |h: &Window| h.get_by_label("Add chain").accesskit_node().is_disabled();
    for wrong in ["1.5", "-5", "10000", "two"] {
        enter(&mut h, "Times for step 1", wrong);
        assert!(off(&h), "accepted {wrong}");
    }
    enter(&mut h, "Times for step 1", "5");
    enter(&mut h, "Seconds apart for step 1", "-1");
    assert!(off(&h));
    enter(&mut h, "Seconds apart for step 1", "2");
    click(&mut h, "Add chain");
    let repeat = saved(&fake).steps.steps[0].repeat().unwrap();
    assert_eq!((repeat.times, repeat.wait_s), (5, 2));
}

/// Up and down go into a group and out of it, and the keyboard goes along,
/// so the same key takes a step as far as it can go.
#[test]
fn steps_walk_through_groups_with_the_keyboard_on_them() {
    let (_, mut h) = new_chain("Prepare");
    add(&mut h, "the chain", "Install git hooks");
    click(&mut h, "+ Add group for the chain");
    add(&mut h, "group 2", "Fetch dependencies");
    h.get_by_label("Move down step 1").focus();
    h.run_ok();
    let on_it = |h: &Window, name: &str| {
        let n = h.get_by_role_and_label(Role::Button, name);
        n.accesskit_node().is_focused()
    };
    for (after, down) in [("step 1.1", true), ("step 1.2", true), ("step 2", false)] {
        h.key_press(egui::Key::Space);
        h.run_ok();
        let way = match down {
            true => "Move down",
            // It is last now: the key that took it there would do nothing.
            false => "Move up",
        };
        assert!(on_it(&h, &format!("{way} {after}")), "at {after}");
    }
    for after in ["step 1.2", "step 1.1", "step 1"] {
        h.key_press(egui::Key::Space);
        h.run_ok();
        let way = if after == "step 1" {
            "Move down"
        } else {
            "Move up"
        };
        assert!(on_it(&h, &format!("{way} {after}")), "back at {after}");
    }
    assert!(shows(&h, "Install git hooks for step 1"));
}

/// What was first has no condition to show: put somewhere else, it gets
/// the careful one rather than one that runs whatever happened.
#[test]
fn a_step_moved_off_the_top_runs_only_if_those_before_it_passed() {
    let (fake, mut h) = new_chain("Prepare");
    add(&mut h, "the chain", "Fetch dependencies");
    add(&mut h, "the chain", "Install git hooks");
    click(&mut h, "Move down step 1");
    click(&mut h, "Add chain");
    let want = chain([on(When::Always, step(HOOKS)), step(DEPS)]);
    assert_eq!(saved(&fake).steps, want);
}

#[test]
fn a_chain_that_cant_run_says_why_and_is_not_saved() {
    let (fake, mut h) = new_chain("Prepare");
    let off = |h: &Window| h.get_by_label("Add chain").accesskit_node().is_disabled();
    assert!(off(&h) && shows(&h, "Add a step to the chain."));
    add(&mut h, "the chain", "Fetch dependencies");
    assert!(!off(&h));
    click(&mut h, "+ Add group for the chain");
    assert!(off(&h) && shows(&h, "Add a step to group 2, or remove it."));
    click(&mut h, "Remove group 2");
    assert!(!off(&h));
    // Its command went while the sheet was open.
    fake.update(|s| s.projects[0].commands[1].deleted = true);
    h.run_ok();
    // It is still told by its name, which a deletion leaves where other
    // computers knew the command.
    assert!(off(&h) && shows(&h, "Fetch dependencies (deleted)"));
    assert!(shows(
        &h,
        "The command of step 1 is gone from this project."
    ));
    let what_to_do = "Choose another command for this step, or remove it.";
    assert!(shows(&h, what_to_do));
    fake.update(|s| s.projects[0].commands[1].label.clear());
    h.run_ok();
    assert!(shows(&h, "Missing command"));
    assert!(fake.actions().is_empty());
}

#[test]
fn a_chain_without_a_folder_offers_to_choose_one() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        crate::ui_support::chains::with_plain(s);
        s.projects[0].folders[0].local_path = None;
    });
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Choose folder for app");
    h.get_by_label("Choose folder for docs");
    click(&mut h, "Run Prepare workspace");
    assert!(shows(&h, "Set the primary folder"));
    click(&mut h, "Choose primary folder…");
    assert!(shows(&h, "Set the primary folder"), "cancelled the picker");
    assert!(fake.actions().is_empty());
    fake.update(|s| s.projects[0].folders[0].local_path = Some("chosen".into()));
    h.run_ok();
    assert!(shows(&h, "make deps"));
    assert!(shows(&h, "Run chain"));
    assert!(fake.actions().is_empty());
}

#[test]
fn a_chain_shows_every_command_before_it_runs() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        crate::ui_support::chains::with_plain(s);
    });
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Run Prepare workspace");
    for text in [
        "git config core.hooksPath .githooks",
        "make deps",
        "If all earlier steps passed",
        "Until it passes, up to 5 times",
    ] {
        assert!(shows(&h, text), "{text}");
    }
    assert!(
        fake.actions().is_empty(),
        "nothing runs before it is looked over"
    );
    click(&mut h, "Run chain");
    let all = &fake.snapshot().projects;
    let p = &all[0];
    let steps: &Chain = p.commands[0].chain.as_ref().unwrap();
    assert_eq!(
        fake.actions(),
        [Action::RunChain(
            p.id,
            p.commands[0].id,
            steps.review(all, p).unwrap(),
            vec![Args::default(); 2]
        )]
    );
}
