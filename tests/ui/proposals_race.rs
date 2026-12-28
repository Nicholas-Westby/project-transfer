//! Nothing a person didn't see gets accepted: Accept's second runs only
//! while the window is in front, so the click that brings it there lands
//! on nothing; and a decision that reaches a proposal after it ended is
//! never silent: the sheet says nothing was saved, and the next proposal
//! waits behind it.

use crate::ui_support::FakeBackend;
use crate::ui_support::a11y::{dialogs, focused_name};
use crate::ui_support::proposals::{self, NEXT, ONE};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, UiState};
use project_transfer::proposals::Decision;
use project_transfer::proposals::ended::{Ended, How};
use project_transfer::ui::App;
use std::sync::Arc;

type H = Harness<'static, App>;

/// A window a twentieth of a second a frame, to tell what comes within a
/// second from what comes after it.
pub(super) fn timed(fake: &Arc<FakeBackend>) -> H {
    timed_at(fake, crate::ui_support::TEST_SIZE)
}

pub(super) fn timed_at(fake: &Arc<FakeBackend>, size: [f32; 2]) -> H {
    let backend = fake.clone();
    Harness::builder()
        .with_size(size)
        .with_step_dt(0.05)
        .build_eframe(move |_cc| {
            crate::ui_support::on_first(backend, Box::new(crate::ui_support::NoPicker))
        })
}

fn off(h: &H, name: &str) -> bool {
    h.get_by_label(name).accesskit_node().is_disabled()
}

#[test]
fn approval_requires_a_full_visible_second_for_each_request() {
    let fake = FakeBackend::seeded();
    let mut h = timed(&fake);
    h.input_mut().focused = false;
    fake.update(|s| {
        let p = &s.projects[0];
        for _ in 0..2 {
            s.approvals.push(
                project_transfer::core::Approval::new(
                    s.peers[0].peer.id,
                    "Desktop",
                    p,
                    &p.commands[0],
                )
                .into(),
            );
        }
    });
    h.run_steps(40);
    assert!(off(&h, "Approve once"));
    h.input_mut().focused = true;
    h.get_by_label("Project Transfer").click();
    h.run_steps(2);
    assert!(fake.actions().is_empty());
    assert!(off(&h, "Approve once"));
    h.get_by_label("Approve once").click();
    h.run_steps(2);
    assert!(fake.actions().is_empty());
    assert!(off(&h, "Approve once"));
    h.run_steps(22);
    assert!(!off(&h, "Approve once"));
    h.get_by_label("Approve once").click();
    h.run_steps(2);
    assert!(matches!(&fake.actions()[..], [Action::AnswerRun(_, true)]));
    fake.update(|s| {
        s.approvals.remove(0);
    });
    h.run_steps(2);
    assert!(off(&h, "Approve once"));
}

/// macOS may send no event for the keyboard that a new window has. eframe asks
/// it before each frame, and hands the app what it said.
#[test]
fn a_window_that_was_never_told_it_has_the_keyboard_is_in_front_all_the_same() {
    let fake = FakeBackend::seeded();
    let mut h = timed(&fake);
    h.input_mut().focused = false;
    fake.update(|s| {
        let p = &s.projects[0];
        let ask =
            project_transfer::core::Approval::new(s.peers[0].peer.id, "Desktop", p, &p.commands[0]);
        s.approvals.push(ask.into());
    });
    h.run_steps(40);
    assert!(off(&h, "Approve once"));
    let mut input = h.input().clone();
    let window = input.viewports.entry(input.viewport_id).or_default();
    window.focused = Some(true);
    let ctx = h.ctx.clone();
    eframe::App::raw_input_hook(h.state_mut(), &ctx, &mut input);
    *h.input_mut() = input;
    h.run_steps(25);
    assert!(!off(&h, "Approve once"));
}

#[test]
fn the_second_starts_again_for_a_window_that_was_minimized() {
    let fake = FakeBackend::seeded();
    let mut h = timed(&fake);
    fake.update(|s| {
        let p = &s.projects[0];
        let ask =
            project_transfer::core::Approval::new(s.peers[0].peer.id, "Desktop", p, &p.commands[0]);
        s.approvals.push(ask.into());
    });
    h.run_steps(25);
    assert!(!off(&h, "Approve once"));
    // Minimized, the window draws no frame: the one it returns in hears
    // that the keyboard left and that it is back, both at once.
    let events = [false, true].map(egui::Event::WindowFocused);
    h.input_mut().events.extend(events);
    h.run_steps(2);
    assert!(off(&h, "Approve once"));
    h.get_by_label("Approve once").click();
    h.run_steps(2);
    assert!(fake.actions().is_empty());
    h.run_steps(22);
    assert!(!off(&h, "Approve once"));
}

#[test]
fn accept_waits_its_second_from_when_the_window_comes_to_the_front() {
    let fake = FakeBackend::seeded();
    let mut h = timed(&fake);
    h.input_mut().focused = false;
    h.run_steps(2);
    fake.update(proposals::new_one);
    // Two seconds in the background: nobody saw it.
    h.run_steps(40);
    assert!(off(&h, "Accept"), "armed in the background");
    let why = h.get_by_label("Accept").accesskit_node().description();
    assert!(
        why.unwrap_or_default().contains("comes to the front"),
        "the reason doesn't say so"
    );
    // The click that brings the window to the front lands on nothing.
    h.input_mut().focused = true;
    h.get_by_label("Accept").click();
    h.run_steps(2);
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    assert!(off(&h, "Accept"));
    // Back in the background, the second starts again when it returns.
    h.run_steps(10);
    h.input_mut().focused = false;
    h.run_steps(30);
    h.input_mut().focused = true;
    h.run_steps(10);
    assert!(off(&h, "Accept"), "armed by a second split in two");
    h.run_steps(15);
    assert!(!off(&h, "Accept"));
    h.get_by_label("Accept").click();
    h.run_steps(2);
    assert!(matches!(
        &fake.actions()[..],
        [Action::Proposal(d)] if matches!(d.items[..], [(0, Decision::Accept { .. })])
    ));
}

/// Desktop Swift Heron's `Tag release`, then the same computer again with
/// a proposal of its own.
fn proposed_twice(s: &mut UiState) {
    proposals::new_one(s);
    proposals::new_one(s);
    s.proposals[1].id = NEXT;
}

fn ended(s: &mut UiState, how: How, too_late: bool) {
    s.proposals.retain(|p| p.id != ONE);
    s.proposals_ended.push(Ended {
        id: ONE,
        how,
        too_late,
    });
}

/// The computer takes its proposal back, and proposes another, as the
/// user accepts: the decision reaches nothing, and the sheet says so
/// before the new proposal shows.
#[test]
fn a_decision_that_comes_too_late_says_nothing_was_saved() {
    let fake = FakeBackend::seeded();
    fake.update(proposed_twice);
    let mut h = timed(&fake);
    h.run_steps(25);
    h.get_by_label("Accept").click();
    h.run_steps(1);
    assert_eq!(fake.actions().len(), 1, "{:?}", fake.actions());
    fake.update(|s| ended(s, How::Withdrawn, false));
    h.run_steps(1);
    // The core hears the decision after the withdrawal.
    fake.update(|s| s.proposals_ended[0].too_late = true);
    h.run_steps(1);
    h.get_by_label("Desktop Swift Heron's proposal no longer waits");
    h.get_by_label(
        "Desktop Swift Heron took it back and proposed again before your decision reached \
         it, so nothing you decided was saved. Read the next one before you decide: it may \
         not be the same.",
    );
    assert_eq!(dialogs(&h).len(), 1, "the next one waits behind it");
    assert_eq!(
        focused_name(&h),
        "Desktop Swift Heron's proposal no longer waits"
    );
    h.key_press(egui::Key::Enter);
    h.run_steps(1);
    assert_eq!(fake.actions().len(), 1, "a key took: {:?}", fake.actions());
    h.get_by_label("Show the next proposal").click();
    h.run_steps(3);
    h.get_by_label("Desktop Swift Heron proposes a new command: Tag release");
    assert!(off(&h, "Accept"), "the next one takes its own second");
}

/// One the user decided gives way to the next at once; one that went any
/// other way while it showed says how.
#[test]
fn a_proposal_that_went_says_how() {
    for (how, said) in [
        (
            How::Withdrawn,
            "Desktop Swift Heron took it back while it showed here, so nothing of it waits for \
             you now. What you accepted of it stays as you accepted it.",
        ),
        (
            How::TurnedAway,
            "It was turned away when proposals were turned off, so nothing of it waits for \
             you now. What you accepted of it stays as you accepted it.",
        ),
        (
            How::Unpaired,
            "Desktop Swift Heron no longer pairs with this computer, so nothing of it waits \
             for you now. What you accepted of it stays as you accepted it.",
        ),
    ] {
        let fake = FakeBackend::seeded();
        fake.update(proposed_twice);
        let mut h = timed(&fake);
        h.run_steps(3);
        fake.update(|s| ended(s, how, false));
        h.run_steps(2);
        h.get_by_label(said);
    }
    // With no word from the core of how, it says what it may have been.
    let fake = FakeBackend::seeded();
    fake.update(proposed_twice);
    let mut h = timed(&fake);
    h.run_steps(3);
    fake.update(|s| s.proposals.retain(|p| p.id != ONE));
    h.run_steps(2);
    h.get_by_label(
        "Desktop Swift Heron took it back, or no longer pairs with this computer, while it \
         showed here, so nothing of it waits for you now. What you accepted of it stays as you \
         accepted it.",
    );
    let fake = FakeBackend::seeded();
    fake.update(proposed_twice);
    let mut h = timed(&fake);
    h.run_steps(3);
    fake.update(|s| ended(s, How::Decided, false));
    h.run_steps(2);
    assert!(
        h.query_by_label("Desktop Swift Heron's proposal no longer waits")
            .is_none()
    );
    h.get_by_label("Desktop Swift Heron proposes a new command: Tag release");
}

#[test]
fn enter_held_while_a_new_item_settles_accepts_nothing() {
    let fake = FakeBackend::seeded();
    let mut h = timed(&fake);
    fake.update(proposals::with_groups);
    h.run_steps(25);
    h.get_by_label("2. Command groups for garden-planner, Unreviewed")
        .click_accesskit();
    h.run_ok();
    h.get_by_label("Accept all").focus();
    h.run_ok();
    assert!(off(&h, "Accept all"));
    for n in 0..30 {
        h.input_mut().events.push(egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: n > 0,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
    assert_eq!(focused_name(&h), "Accept all");
    assert!(!off(&h, "Accept all"));
    assert!(fake.actions().is_empty());
}
