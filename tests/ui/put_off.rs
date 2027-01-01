//! Requests that their user puts off with Decide later: what the inbox says
//! of each, and that none of them stands in the way of anything else.

use super::chains::click;
use crate::ui_support::{FakeBackend, remote::DESKTOP, ui_harness, with_pair_prompt};
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Approval, OutgoingPairView, PairState, PromptState, UiState};
use project_transfer::remote_commands::pull_files;
use project_transfer::transfer::projects::now_ms;
use std::time::{Duration, Instant};

const HERON: &str = "Desktop Swift Heron";

/// A pairing that this computer's user started, at its code.
fn started_here(s: &mut UiState) {
    s.pairing = Some(OutgoingPairView {
        target_name: "Studio Amber Crane".into(),
        code: Some("914 143".into()),
        state: PairState::Confirm,
        other_accepted: false,
        answer_by_ms: None,
    });
}

#[test]
fn a_pairing_started_here_shows_its_code_while_a_request_is_put_off() {
    let f = FakeBackend::seeded();
    f.update(with_pair_prompt);
    let mut h = ui_harness(f.clone());
    click(&mut h, "Decide later");
    f.update(started_here);
    h.run_ok();
    h.get_by_label("Does Studio Amber Crane show this code?");
    h.get_by_label("914 143");
    click(&mut h, "Codes match");
    assert_eq!(f.actions().len(), 1, "{:?}", f.actions());
    // Its answer over, the request still waits where it was put.
    f.update(|s| s.pairing = None);
    h.run_ok();
    click(&mut h, "Inbox. 1 waiting");
    h.get_by_label("Mini Brisk Lynx asks to pair with this computer.");
}

/// Activity has the reason by then, and a sheet would take the keyboard off
/// whatever its user went on with.
#[test]
fn a_put_off_pairing_that_ends_leaves_without_a_sheet() {
    for end in [PromptState::Failed("It stopped.".into()), PromptState::Done] {
        let f = FakeBackend::seeded();
        f.update(with_pair_prompt);
        let mut h = ui_harness(f.clone());
        click(&mut h, "Decide later");
        h.get_by_label("Inbox. 1 waiting");
        f.update(|s| s.pair_prompt.as_mut().unwrap().state = end.clone());
        h.run_ok();
        assert!(h.query_by_label("Done").is_none(), "{end:?}");
        assert!(h.query_by_label("Inbox. 1 waiting").is_none(), "{end:?}");
        // The next request is another one, and asks as the first did.
        f.update(|s| {
            with_pair_prompt(s);
            s.pair_prompt.as_mut().unwrap().code = "305 118".into();
        });
        h.run_ok();
        h.get_by_label("305 118");
        h.get_by_label("Decline");
        assert!(f.actions().is_empty(), "{:?}", f.actions());
    }
}

#[test]
fn the_inbox_says_who_asks_for_what_and_for_how_long() {
    let f = FakeBackend::seeded();
    f.update(|s| {
        with_pair_prompt(s);
        s.pair_prompt.as_mut().unwrap().answer_by_ms = Some(now_ms() + 110_000);
        let p = s.projects[0].clone();
        for c in [&p.commands[1], &pull_files(&[DESKTOP], 5)] {
            let mut ask = Approval::new(DESKTOP, HERON, &p, c);
            ask.expires = Instant::now() + Duration::from_secs(330);
            s.approvals.push(ask.into());
        }
    });
    let mut h = ui_harness(f.clone());
    for _ in 0..3 {
        click(&mut h, "Decide later");
    }
    click(&mut h, "Inbox. 3 waiting");
    h.get_by_label("Mini Brisk Lynx asks to pair with this computer.");
    h.get_by_label_contains("Expires in 1:");
    h.get_by_label(&format!(
        "{HERON} requests “Fetch dependencies” in “garden-planner”."
    ));
    // Whose pull it is, which the name alone doesn't say.
    h.get_by_label(&format!("From this computer to {HERON}"));
    assert_eq!(h.get_all_by_label_contains("Expires in 5:").count(), 2);
    // Nothing here is cleared, so nothing speaks of that.
    assert!(h.query_by_label_contains("Clear all").is_none());
    click(&mut h, &format!("Review Pull files for {HERON}"));
    h.get_by_label("Approve remote request?");
    click(&mut h, "Decide later");
    click(&mut h, "Inbox. 3 waiting");
    click(&mut h, "Review the pairing with Mini Brisk Lynx");
    h.get_by_label("481 205");
    assert!(f.actions().is_empty());
}
