//! The proposal sheet by keyboard, and nothing sliding under it: Accept
//! takes no key until what it accepts has shown for a second, the order
//! the keys go in passes every item before Accept all, the keyboard goes
//! on to the next item after a decision, and a proposal that takes
//! another's place inherits nothing of it.

use crate::ui_support::a11y::{dialogs, focused_name};
use crate::ui_support::proposals::{self, ONE};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::proposals::ended::{Ended, How};
use project_transfer::proposals::{Decide, Decision, State, shown};
use project_transfer::ui::{App, Backend};

type H = Harness<'static, App>;

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_ok();
}

fn settle(h: &mut H) {
    h.run_steps(5);
    h.run_ok();
}

/// Tabs on until the keyboard is on `name`, as a person would, and says
/// what it passed on the way.
fn tab_to(h: &mut H, name: &str) -> Vec<String> {
    let mut passed = Vec::new();
    for _ in 0..80 {
        let now = focused_name(h);
        if now == name {
            return passed;
        }
        passed.push(now);
        press(h, Key::Tab);
    }
    panic!("Tab never came to {name}; it is on {:?}", focused_name(h));
}

/// The one decision the window sent.
fn decided(fake: &FakeBackend) -> Decide {
    match &fake.actions()[..] {
        [Action::Proposal(d)] => d.clone(),
        other => panic!("expected one decision, got {other:?}"),
    }
}

#[test]
fn accept_takes_no_click_or_key_until_what_it_accepts_has_shown_a_second() {
    let fake = FakeBackend::seeded();
    let backend = fake.clone();
    // A twentieth of a second a frame, to tell what comes within the
    // second from what comes after it.
    let mut h = Harness::builder()
        .with_size(crate::ui_support::TEST_SIZE)
        .with_step_dt(0.05)
        .build_eframe(move |_cc| {
            crate::ui_support::on_first(backend, Box::new(crate::ui_support::NoPicker))
        });
    h.run_steps(6);
    fake.update(proposals::new_one);
    h.run_ok();
    let shown_at = h.ctx.input(|i| i.time);
    let accept = h.get_by_label("Accept");
    assert!(accept.accesskit_node().is_disabled(), "said to be off");
    let why = accept.accesskit_node().description().unwrap_or_default();
    assert!(
        why.starts_with("Accept takes no click or key for a second"),
        "{why}"
    );
    h.get_by_label("Accept").click();
    h.run_ok();
    // A click on what takes none leaves the keyboard nowhere, as anywhere.
    h.get_by_label("Accept").focus();
    h.run_ok();
    press(&mut h, Key::Enter);
    let then = h.ctx.input(|i| i.time);
    assert!(then - shown_at < 1.0, "the test took {} s", then - shown_at);
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    // The keyboard stays on it meanwhile, and once it has, a key takes.
    h.run_steps(25);
    h.run_ok();
    assert_eq!(focused_name(&h), "Accept");
    press(&mut h, Key::Enter);
    assert!(matches!(
        decided(&fake).items[..],
        [(0, Decision::Accept { .. })]
    ));
}

#[test]
fn accepting_by_keyboard_saves_what_the_sheet_showed() {
    let fake = FakeBackend::seeded();
    fake.update(proposals::new_one);
    let mut h = ui_harness(fake.clone());
    // What nobody here asked for takes no key meant for something else:
    // the keyboard starts on the title.
    assert_eq!(
        focused_name(&h),
        "Desktop Swift Heron proposes a new command: Tag release"
    );
    let passed = tab_to(&mut h, "Accept");
    // On its way it passed the item and the reply.
    assert!(
        passed.contains(&"New command: Tag release in garden-planner".to_string()),
        "{passed:?}"
    );
    assert!(passed.contains(&"Reply to Desktop Swift Heron".to_string()));
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    settle(&mut h);
    press(&mut h, Key::Enter);
    let s = fake.snapshot();
    let want = shown(&s.proposals[0], 0, &s.projects, &s.me.input_types);
    let d = decided(&fake);
    assert_eq!(
        (d.id, d.items),
        (
            ONE,
            vec![(
                0,
                Decision::Accept {
                    shown: want.unwrap().hash
                }
            )]
        )
    );
}

#[test]
fn rejecting_by_keyboard_sends_the_reply() {
    let fake = FakeBackend::seeded();
    fake.update(proposals::new_one);
    let mut h = ui_harness(fake.clone());
    let reason = "Reason if you reject this: Tag release in garden-planner";
    tab_to(&mut h, reason);
    h.get_by_label(reason).type_text("Needs a login.");
    h.run_ok();
    tab_to(&mut h, "Reply to Desktop Swift Heron");
    h.get_by_label("Reply to Desktop Swift Heron")
        .type_text("Use the deploy key instead.");
    h.run_ok();
    tab_to(&mut h, "Reject");
    press(&mut h, Key::Enter);
    let d = decided(&fake);
    assert_eq!(
        d.items,
        vec![(0, Decision::Reject("Needs a login.".into()))]
    );
    assert_eq!(d.reply, "Use the deploy key instead.");
}

#[test]
fn after_an_item_is_decided_the_keyboard_goes_on_to_the_next_one_waiting() {
    let fake = FakeBackend::seeded();
    fake.update(proposals::ten);
    let mut h = ui_harness(fake.clone());
    let title = focused_name(&h);
    tab_to(&mut h, "Reject Lint in garden-planner");
    press(&mut h, Key::Enter);
    assert_eq!(
        decided(&fake).items,
        vec![(0, Decision::Reject(String::new()))]
    );
    // The core takes it in.
    fake.update(|s| s.proposals[0].items[0].state = State::Rejected);
    h.run_ok();
    let now = focused_name(&h);
    assert_eq!(
        now,
        "2. New command: Run tests in garden-planner, Reviewing"
    );
    assert_ne!(now, title);
    h.get_by_label("You rejected Lint in garden-planner. 8 items still wait.");
    // It, and the one rejected before.
    h.get_by_label("1. New command: Lint in garden-planner, Rejected");
    h.get_by_label("3. New command: Tag release in garden-planner, Rejected");
    // Enter there only folds it.
    press(&mut h, Key::Enter);
    assert_eq!(fake.actions().len(), 1);
    assert!(
        h.query_by_label("Lint before each push from Desktop Swift Heron.")
            .is_none()
    );
    assert!(
        h.query_by_label("Reject Run tests in garden-planner")
            .is_none()
    );
    tab_to(&mut h, "1. New command: Lint in garden-planner, Rejected");
    press(&mut h, Key::Enter);
    h.get_by_label("Lint before each push from Desktop Swift Heron.");
    h.get_by_label("Rejected: nothing of it changed on this computer.");
}

/// What became of an item is said in words, as what it did here.
#[test]
fn an_accepted_item_says_what_it_did_here() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        proposals::ten(s);
        let command = s.projects[0].commands[0].id;
        s.proposals[0].items[0].state = State::Accepted { command };
        s.proposals[0].items[9].state = State::Accepted { command };
    });
    let mut h = ui_harness(fake);
    // By the name it was saved by.
    h.get_by_label("1. New command: Install git hooks in garden-planner, Accepted")
        .click_accesskit();
    h.run_ok();
    h.get_by_label("Accepted and saved as Install git hooks in garden-planner. Desktop Swift Heron cannot run it directly.");
    h.get_by_label("10. Pull files for tide-tables, Accepted")
        .click_accesskit();
    h.run_ok();
    h.get_by_label(
        "Accepted: Desktop Swift Heron may pull the files of tide-tables from this computer.",
    );
}

/// One that goes while it shows is said to have gone, and the next shows
/// only once its user goes on: a key meant for the one that went lands
/// on nothing of the next.
#[test]
fn a_proposal_that_goes_while_it_shows_says_so_and_the_next_waits() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        proposals::new_one(s);
        proposals::another(s);
    });
    let mut h = ui_harness(fake.clone());
    tab_to(&mut h, "Reject");
    fake.update(|s| {
        s.proposals.remove(0);
    });
    h.run_ok();
    h.get_by_label("Desktop Swift Heron's proposal no longer waits");
    assert!(
        h.query_by_label("Laptop Quiet Finch proposes a new command: Tag release")
            .is_none()
    );
    press(&mut h, Key::Enter);
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    h.get_by_label("Show the next proposal").click();
    h.run_ok();
    h.get_by_label("Laptop Quiet Finch proposes a new command: Tag release");
    assert_eq!(dialogs(&h).len(), 1);
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}

/// One its user decided whole gives way to the next at once, which takes
/// none of its keyboard: the next starts on its title.
#[test]
fn the_next_proposal_inherits_no_keyboard() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        proposals::new_one(s);
        proposals::another(s);
    });
    let mut h = ui_harness(fake.clone());
    tab_to(&mut h, "Reject");
    press(&mut h, Key::Enter);
    assert_eq!(
        decided(&fake).items,
        vec![(0, Decision::Reject(String::new()))]
    );
    // The core decided it, and says so with what waits.
    fake.update(|s| {
        s.proposals.remove(0);
        s.proposals_ended.push(Ended {
            id: ONE,
            how: How::Decided,
            too_late: false,
        });
    });
    h.run_ok();
    assert_eq!(
        focused_name(&h),
        "Laptop Quiet Finch proposes a new command: Tag release"
    );
    press(&mut h, Key::Enter);
    assert_eq!(fake.actions().len(), 1, "{:?}", fake.actions());
}

#[test]
fn a_revision_is_sent_by_the_sheets_accept_button() {
    let fake = FakeBackend::seeded();
    fake.update(proposals::new_one);
    let mut h = ui_harness(fake.clone());
    tab_to(&mut h, "Revise for Tag release in garden-planner");
    press(&mut h, Key::Enter);
    tab_to(&mut h, "Allow Desktop Swift Heron to run this directly");
    press(&mut h, Key::Space);
    tab_to(&mut h, "Accept");
    settle(&mut h);
    press(&mut h, Key::Enter);
    let d = decided(&fake);
    let Decision::Revise(revision) = &d.items[0].1 else {
        panic!("missing revision")
    };
    assert!(!revision.remote);
    assert_eq!(revision.text.label, "Tag release");
}

#[test]
fn revising_push_files_can_require_approval_but_cannot_change_the_script() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        proposals::new_one(s);
        s.proposals[0].items[0].what = project_transfer::proposals::What::PushFiles;
    });
    let mut h = ui_harness(fake.clone());
    tab_to(&mut h, "Revise for Push files for garden-planner");
    press(&mut h, Key::Enter);
    assert!(h.query_by_label("Command").is_none());
    tab_to(&mut h, "Require approval for every remote run");
    press(&mut h, Key::Space);
    tab_to(&mut h, "Allow Push files");
    settle(&mut h);
    press(&mut h, Key::Enter);
    let d = decided(&fake);
    let Decision::Revise(revision) = &d.items[0].1 else {
        panic!("missing revision")
    };
    assert!(revision.gated && revision.remote && revision.text.line.is_empty());
}
