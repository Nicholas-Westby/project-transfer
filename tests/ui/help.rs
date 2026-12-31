//! Help, and the control API's part of Settings: the instructions for an
//! assistant are there to copy, and the API can be turned off. The time
//! remote commands get is set beside it.

use super::chains::{click, enter};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::control::help::{Info, in_short, instructions};
use project_transfer::core::{Action, ControlState};
use project_transfer::model::ControlApi;
use project_transfer::ui::{App, Backend};
use std::sync::Arc;

const BOX: &str = "Let programs on this computer use the control API";

fn open_help(h: &mut Harness<'static, App>) {
    h.get_by_role_and_label(Role::Button, "Help").click();
    h.run();
}

/// The seed with the control API turned off in Settings.
fn turned_off() -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.me.control_api = ControlApi::Off;
        s.control = ControlState::Off;
    });
    fake
}

/// What the app put on the clipboard in the frames after a click.
fn copied(h: &mut Harness<'static, App>) -> Option<String> {
    for _ in 0..6 {
        h.step();
        for c in &h.output().platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = c {
                return Some(text.clone());
            }
        }
    }
    None
}

#[test]
fn help_has_the_control_api_instructions_to_copy_for_an_assistant() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    open_help(&mut h);
    // Help opens on this topic, marked as the one shown.
    let tab = h.get_by_role_and_label(Role::Button, "Control API");
    assert_eq!(tab.accesskit_node().toggled(), Some(Toggled::True));
    h.get_by_label_contains("The control API is on at");
    let s = fake.snapshot();
    let ControlState::On { url, file } = &s.control else {
        panic!("the seed has the API on");
    };
    let info = Info {
        url,
        file,
        computer: &s.me.name,
    };
    // Shown to read, and the same text to copy: the short version, which
    // tells an assistant where to read on, unless all of it is chosen.
    for (version, text) in [
        ("Short version", in_short(&info)),
        ("Complete version", instructions(&info)),
    ] {
        h.get_by_role_and_label(Role::Button, version)
            .click_accesskit();
        h.run();
        let chosen = h.get_by_role_and_label(Role::Button, version);
        assert_eq!(chosen.accesskit_node().toggled(), Some(Toggled::True));
        assert!(h.query_by_label("Copied.").is_none(), "{version}");
        h.get_by_label(&text);
        h.get_by_role_and_label(Role::Button, "Copy instructions")
            .click_accesskit();
        assert_eq!(copied(&mut h).as_deref(), Some(text.as_str()));
        h.run();
        h.get_by_label("Copied.");
    }
    h.get_by_role_and_label(Role::Button, "Close").click();
    h.run();
    assert!(h.query_by_label("Control API").is_none());
    assert_eq!(fake.actions(), vec![]);
}

#[test]
fn help_says_when_the_control_api_is_off_and_leads_to_the_setting() {
    let mut h = ui_harness(turned_off());
    open_help(&mut h);
    h.get_by_label_contains("The control API is off");
    assert!(
        h.query_by_role_and_label(Role::Button, "Copy instructions")
            .is_none()
    );
    h.get_by_role_and_label(Role::Button, "Open Settings")
        .click();
    h.run();
    // Settings is long and this is its last part: it opens scrolled to it,
    // far enough that the box can be clicked.
    let on = h.get_by_role_and_label(Role::CheckBox, BOX);
    assert_eq!(on.accesskit_node().toggled(), Some(Toggled::False));
    // The keyboard is on it too, so Space turns it on.
    assert!(on.is_focused());
    on.click();
    h.run();
    let on = h.get_by_role_and_label(Role::CheckBox, BOX);
    assert_eq!(on.accesskit_node().toggled(), Some(Toggled::True));
}

#[test]
fn help_says_why_the_control_api_could_not_start() {
    let fake = FakeBackend::seeded();
    let why = "The control API could not start: no port was free. Turn it off and on again \
               in Settings to try once more.";
    fake.update(|s| s.control = ControlState::Failed(why.into()));
    let mut h = ui_harness(fake);
    open_help(&mut h);
    h.get_by_label(why);
}

#[test]
fn settings_turn_the_control_api_off_and_on() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_role_and_label(Role::Button, "Settings").click();
    h.run();
    h.get_by_label("Advanced").click();
    h.run();
    let on = h.get_by_role_and_label(Role::CheckBox, BOX);
    assert_eq!(on.accesskit_node().toggled(), Some(Toggled::True));
    // Where it answers and the file with its token, for a person to find.
    h.get_by_label_contains("http://127.0.0.1:47821");
    h.get_by_label_contains("control-api.json");
    // Settings' last part, out of sight until scrolled to: not a click by
    // position.
    on.click_accesskit();
    h.run();
    h.get_by_role_and_label(Role::Button, "Save settings")
        .click();
    h.run();
    assert_eq!(fake.actions(), vec![Action::SetControlApi(false)]);
}

#[test]
fn saving_settings_untouched_leaves_the_control_api_alone() {
    let fake = turned_off();
    let mut h = ui_harness(fake.clone());
    h.get_by_role_and_label(Role::Button, "Settings").click();
    h.run();
    h.get_by_label("Advanced").click();
    h.run();
    let off = h.get_by_role_and_label(Role::CheckBox, BOX);
    assert_eq!(off.accesskit_node().toggled(), Some(Toggled::False));
    h.get_by_role_and_label(Role::Button, "Save settings")
        .click();
    h.run();
    assert_eq!(fake.actions(), vec![]);
}

#[test]
fn help_says_how_to_work_the_window_by_keyboard_and_screen_reader() {
    let mut h = ui_harness(FakeBackend::seeded());
    h.get_by_label("Help").click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Keyboard, screen readers and text size")
        .click();
    h.run();
    for heading in ["Keyboard", "Screen readers", "Text size"] {
        h.get_by_role_and_label(Role::Heading, heading);
    }
    h.get_by_label_contains("Shift and Tab to the one before");
    h.get_by_label_contains("Right opens it and Left shuts it");
    h.get_by_label_contains("Space ticks or unticks one, Enter opens its file");
    h.get_by_label_contains("and Up or Down on its row");
    h.get_by_label_contains("such as \"Edit Fetch dependencies\"");
    h.get_by_label_contains("less than 30 seconds left");
    h.get_by_label_contains("An older copy of the app on the other computer still stops");
}

#[test]
fn settings_stop_programs_pushing_and_pulling() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_role_and_label(Role::Button, "Settings").click();
    h.run();
    h.get_by_label("Advanced").click();
    h.run();
    let on = h.get_by_role_and_label(Role::CheckBox, "Let programs push and pull projects");
    assert_eq!(on.accesskit_node().toggled(), Some(Toggled::True));
    h.get_by_label_contains("Turning this off stops one that is under way too.");
    on.click_accesskit();
    h.run();
    h.get_by_role_and_label(Role::Button, "Save settings")
        .click();
    h.run();
    assert_eq!(fake.actions(), vec![Action::SetControlTransfers(false)]);
}

#[test]
fn settings_only_save_whole_minutes_in_range() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Settings");
    click(&mut h, "Advanced");
    enter(&mut h, "Timeout in minutes", "61");
    h.get_by_label("Enter a whole number from 1 to 60 minutes.");
    assert!(
        h.get_by_label("Save settings")
            .accesskit_node()
            .is_disabled()
    );
    enter(&mut h, "Timeout in minutes", "15");
    click(&mut h, "Save settings");
    assert!(
        fake.actions()
            .contains(&Action::SetRemoteTimeout(15.try_into().unwrap()))
    );
}

#[test]
fn search_across_topics_opens_file_recovery_even_with_the_api_off() {
    let fake = turned_off();
    let mut h = ui_harness(fake.clone());
    open_help(&mut h);
    enter(&mut h, "Search help", "shift tab");
    h.get_by_label_contains("Shift and Tab to the one before");
    enter(&mut h, "Search help", "/v1/notify");
    h.get_by_label_contains("\"subject\": \"Build passed\"");
    enter(&mut h, "Search help", "xyzzy");
    h.get_by_label_contains("No matching help");
    click(&mut h, "Clear search help");
    h.get_by_label_contains("The control API is off");
    enter(&mut h, "Search help", "RollBack");
    h.get_by_label_contains("Settings → Advanced → Recovery history");
    click(&mut h, "Open recovery history");
    h.get_by_label("Recovery history");
    assert_eq!(fake.actions(), vec![Action::ShowRecovery]);
}

/// The API's help is found by its lines and their headings. Found by the
/// topic's name too, "api" listed every line of it.
#[test]
fn a_search_finds_the_apis_help_by_line_and_heading_not_by_its_topic() {
    let mut h = ui_harness(turned_off());
    open_help(&mut h);
    let notify = "plain text of up to 2,000 characters";
    enter(&mut h, "Search help", "api");
    h.get_by_label_contains("With this API a program here works with");
    assert!(h.query_by_label_contains(notify).is_none());
    // A heading brings its whole section, under its own name.
    enter(&mut h, "Search help", "scratchpad notes");
    h.get_by_label("Control API: Scratchpad notes");
    h.get_by_label_contains("\"action\":\"clear\"");
    assert!(h.query_by_label_contains(notify).is_none());
    enter(&mut h, "Search help", "notification plain");
    h.get_by_label("Control API: Send a notification");
    h.get_by_label_contains(notify);
    // The guide names the controls as the window does.
    enter(&mut h, "Search help", "discovery");
    h.get_by_label_contains("choose Pair another computer… and add it by the address");
    enter(&mut h, "Search help", "how long");
    h.get_by_label_contains("Choose History beside a command");
}
