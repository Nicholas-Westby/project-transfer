//! What a tooltip explains reaches the keyboard and a screen reader too: a
//! control's help is its description and shows while it has the keyboard; a
//! control that is off says why in words; a badge opens its meaning; a cut
//! path keeps its whole text.

mod ui_support;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use ui_support::remote::offered;
use ui_support::{FakeBackend, NoPicker, SMALLEST, build, ui_harness};

#[test]
fn sync_says_what_it_does_to_a_screen_reader_and_with_the_keyboard_on_it() {
    let mut h = ui_harness(FakeBackend::seeded());
    let sync = h.get_by_role_and_label(Role::Button, "Sync with Desktop Swift Heron");
    let said = sync.accesskit_node().description().unwrap_or_default();
    assert!(said.starts_with("Pushes or pulls"), "{said:?}");
    sync.focus();
    h.run();
    h.get_by_label_contains("whichever way has more files with newer changes");
}

#[test]
fn the_primary_badge_opens_what_it_means() {
    let mut h = ui_harness(FakeBackend::seeded());
    let badge = h.get_by_role_and_label(Role::Button, "Primary");
    let said = badge.accesskit_node().description().unwrap_or_default();
    assert_eq!(said, "Commands run in the primary folder.");
    badge.click();
    h.run();
    h.get_by_label("Commands run in the primary folder.");
}

#[test]
fn a_command_that_cannot_run_says_why_in_words() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        offered(s, "./token.sh");
        s.peers[0].online = false;
    });
    let h = build(fake, Box::new(NoPicker), [1100.0, 1040.0], 1.0, false);
    let run = h.get_by_role_and_label(Role::Button, "Run API token");
    let said = run.accesskit_node().description().unwrap_or_default();
    assert_eq!(said, "Desktop Swift Heron is offline.");
    assert!(
        h.query_all_by_label("Desktop Swift Heron is offline.")
            .any(|n| n.accesskit_node().role() == Role::Label),
        "the reason is on screen in words"
    );
}

#[test]
fn a_cut_path_keeps_its_whole_text() {
    let h = build(
        FakeBackend::seeded(),
        Box::new(NoPicker),
        SMALLEST,
        1.0,
        false,
    );
    h.get_by_label("/Users/jdoe/Dev/garden-planner/plant-data");
}
