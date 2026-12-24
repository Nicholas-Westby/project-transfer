//! Every screen of the screenshot set holds to what a screen reader needs
//! (`ui_support::lint`), and the states the eye reads off the screen are
//! said too: which project shows, whether a list is open, which computer
//! is chosen, that an update waits behind the cog.

use crate::ui_support::{FakeBackend, NoPicker, SMALLEST, build, sample_preview, ui_harness};
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{TransferState, UpdateState, UpdateStep};

#[test]
fn every_screen_names_its_controls_and_says_what_they_are() {
    let faults = crate::ui_support::shots::lint_all();
    assert!(
        faults.is_empty(),
        "{} faults:\n{}",
        faults.len(),
        faults.join("\n")
    );
}

#[test]
fn the_project_list_says_which_project_shows() {
    let h = ui_harness(FakeBackend::seeded());
    let toggled = |name: &str| {
        let row = h.get_by_role_and_label(Role::Button, name);
        row.accesskit_node().data().toggled()
    };
    assert_eq!(toggled("garden-planner"), Some(Toggled::True));
    assert_eq!(toggled("tide-tables"), Some(Toggled::False));
}

#[test]
fn activity_says_whether_it_is_open() {
    let mut h = ui_harness(FakeBackend::seeded());
    let open = |h: &egui_kittest::Harness<'static, project_transfer::ui::App>| {
        let b = h.get_by_role_and_label(Role::Button, "Activity");
        b.accesskit_node().data().is_expanded()
    };
    assert_eq!(open(&h), Some(false));
    h.get_by_role_and_label(Role::Button, "Activity").click();
    h.run();
    assert_eq!(open(&h), Some(true));
}

#[test]
fn a_preview_list_header_says_whether_it_is_open() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.transfer = TransferState::Ready(sample_preview(s)));
    let h = ui_harness(fake);
    let headers: Vec<_> = h.get_all_by_role(Role::DisclosureTriangle).collect();
    assert!(!headers.is_empty());
    for header in headers {
        let a = header.accesskit_node();
        assert!(
            a.data().is_expanded().is_some(),
            "{:?} says neither",
            a.label()
        );
    }
}

#[test]
fn the_computer_picker_says_which_computer_is_chosen() {
    let h = ui_harness(FakeBackend::seeded());
    let picker = h.get_by_role(Role::ComboBox);
    let a = picker.accesskit_node();
    assert_eq!(a.value().as_deref(), Some("Desktop Swift Heron"));
    let called = a.label().unwrap_or_default();
    assert!(called.starts_with("Desktop Swift Heron"), "{called:?}");
}

#[test]
fn an_update_behind_the_cog_is_said() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        // With two rows the update can move back into view. At the
        // largest text size even the first row has no space for it, nor
        // beside a name that is cut short for the spinner of one under way.
        s.me.text_size = project_transfer::model::TextSize(200);
        s.me.name = "Workshop MacBook Pro 16-inch beside the lathe".into();
        let picked = s.selected_peer;
        if let Some(p) = s.peers.iter_mut().find(|p| Some(p.peer.id) == picked) {
            p.peer.name = "Upstairs Windows Desktop".into();
            p.online = false;
        }
    });
    let mut h = build(fake.clone(), Box::new(NoPicker), SMALLEST, 1.0, false);
    let version = || "0.1.95".to_string();
    let under_way = UpdateState::Updating {
        version: version(),
        step: UpdateStep::Building,
        detail: String::new(),
    };
    for (update, said) in [
        (UpdateState::Off, "Settings"),
        (
            UpdateState::Available(version()),
            "Settings, update available",
        ),
        (under_way, "Settings, update under way"),
        (
            UpdateState::Installed(version()),
            "Settings, update installed",
        ),
    ] {
        fake.update(|s| s.update = update);
        h.run_ok();
        h.get_by_role_and_label(Role::Button, said);
    }
}
