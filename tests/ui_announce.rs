//! What changes by itself is said without being asked, and an error is said
//! at once and tied to its field.

mod ui_support;

use egui::accesskit::{Invalid, Live, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use ui_support::{FakeBackend, open_computers, ui_harness};

#[test]
fn the_latest_activity_line_is_said_when_it_changes() {
    let h = ui_harness(FakeBackend::seeded());
    let line = h.get_by_label_contains("Laptop Quiet Finch went offline.");
    assert_eq!(line.accesskit_node().live(), Live::Polite);
}

#[test]
fn a_wrong_address_is_said_at_once_and_marks_its_field() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.address_error = Some(project_transfer::address::NOT_LOCAL.into()));
    let mut h = ui_harness(fake);
    open_computers(&mut h);
    let field = h.get_by_role_and_label(Role::TextInput, "Address of the other computer");
    assert_eq!(field.accesskit_node().data().invalid(), Some(Invalid::True));
    let error = h.get_by_label_contains("isn't on your local network");
    assert_eq!(error.accesskit_node().live(), Live::Assertive);
    let by = field.accesskit_node().data().described_by().to_vec();
    // The tree's own id of a node is the high half of the one it is known by.
    let local = egui::accesskit::NodeId((u128::from(error.accesskit_node().id()) >> 64) as u64);
    assert!(by.contains(&local), "{by:?}");
}

#[test]
fn copying_the_help_text_says_so() {
    let mut h = ui_harness(FakeBackend::seeded());
    h.get_by_label("Help").click();
    h.run();
    h.get_by_label("Copy instructions").click();
    h.run();
    let copied = h.get_by_label_contains("Copied");
    assert_eq!(copied.accesskit_node().live(), Live::Polite);
}
