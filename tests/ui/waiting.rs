//! What a sheet waits for stands beside a spinner and wraps there. In a
//! row a label stays on one line, however long, so the sheet grew with it
//! or was cut off at the right.

use crate::ui_support::remote::DESKTOP;
use crate::ui_support::{FakeBackend, open_computers, ui_harness, with_pair_prompt};
use egui_kittest::kittest::Queryable;
use project_transfer::core::{OutgoingPairView, PairState, PromptState, TransferState, UiState};
use project_transfer::model::Direction;
use project_transfer::transfer::TransferRequest;

const LONG: &str = "Living Room Virtual Machine Swift Wombat by the Window";
/// How far egui lets a line that wraps reach past its room.
const SLACK: f32 = 1.0;

/// Puts a sheet up that waits for the computer called that.
type Waits = fn(&mut UiState, &str);

fn comparing(s: &mut UiState, name: &str) {
    s.peers[0].peer.name = name.into();
    s.by_program = Some(TransferRequest {
        peer: DESKTOP,
        project: s.projects[0].id,
        direction: Direction::Pull,
        send_everything: false,
        only_chosen: false,
    });
    s.transfer = TransferState::Preparing;
}

fn pairing(s: &mut UiState, name: &str) {
    s.pairing = Some(OutgoingPairView {
        target_name: name.into(),
        code: Some("481 205".into()),
        state: PairState::Waiting,
        other_accepted: false,
        answer_by_ms: None,
    });
}

fn asked_to_pair(s: &mut UiState, name: &str) {
    with_pair_prompt(s);
    let prompt = s.pair_prompt.as_mut().unwrap();
    prompt.from_name = name.into();
    prompt.state = PromptState::Waiting;
}

#[test]
fn a_long_name_leaves_a_waiting_sheet_as_wide_as_a_short_one() {
    let sheets: [(Waits, &str, &str); 3] = [
        (comparing, "Nothing is written yet.", "Cancel"),
        (pairing, "Waiting for someone to accept", "Stop waiting"),
        (asked_to_pair, "to confirm the code.", "Cancel pairing"),
    ];
    for (set, words, button) in sheets {
        let ends = ["Attic", LONG].map(|name| {
            let fake = FakeBackend::seeded();
            fake.update(|s| set(s, name));
            let h = ui_harness(fake);
            let text = h.get_by_label_contains(words).rect().right();
            let end = h.get_by_label(button).rect().right();
            assert!(text <= end + SLACK, "{words} {text} past {end}");
            end
        });
        assert_eq!(ends[0], ends[1], "{words}");
    }
}

/// As on most days: nobody new on the network.
#[test]
fn the_computers_sheet_is_whole_while_it_looks_for_others() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.discovered.clear());
    let mut h = ui_harness(fake);
    open_computers(&mut h);
    let end = h.get_by_label("Close").rect().right();
    for text in ["another computer on this network", "Type the address"] {
        let right = h.get_by_label_contains(text).rect().right();
        assert!(right <= end + SLACK, "{text}: {right} past {end}");
    }
    let unpair = h.get_by_label("Unpair Desktop Swift Heron").rect().right();
    assert!(unpair <= end + SLACK, "Unpair: {unpair} past {end}");
}
