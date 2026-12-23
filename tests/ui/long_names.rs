//! A long name or path goes on to more lines in its sheet. In a row a
//! label stays on one line unless told, so the button after it was pushed
//! out of sight, and the sheet grew too wide or scrolled sideways.

use super::file_inputs::Picker;
use crate::ui_support::typed::{ticket, typed, with_release};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build, open_computers, with_older_pairing};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::ui::widgets::display_path;
use project_transfer::ui::{App, Sheet};
use std::path::Path;
use std::sync::Arc;

/// As a design tool names what it exports.
const FILE: &str = "checkout-page-with-every-state-of-the-form-exported-from-the-design-tool-at-\
                    twice-its-size.svg";
const COMPUTER: &str =
    "Living Room Virtual Machine Swift Wombat by the Window, Second From the Left";
const FOLDER: &str = "/Users/jdoe/Documents/Customers/Orchard Company/2026/Websites/Shop front/\
                      checkout-page-redesign";
const TYPE: &str = "Ticket number of the issue tracker the customer opened for the checkout page";

/// As the app opens, and the smallest window with text at 150%.
const WINDOWS: [[f32; 2]; 2] = [SIZE, [600.0, 400.0]];
/// How far egui lets a line that wraps reach past its room.
const SLACK: f32 = 1.0;

fn window(fake: Arc<FakeBackend>, size: [f32; 2]) -> Harness<'static, App> {
    build(fake, Box::new(NoPicker), size, 1.0, false)
}

/// By name, wherever it is scrolled to: the smallest window has little in
/// sight.
fn click(h: &mut Harness<'static, App>, name: &str) {
    h.get_by_label(name).click_accesskit();
    h.run();
}

/// Where the open sheet ends at the right, by `last`, the button at its
/// edge. Each of `names` ends there too, or before it.
fn end(h: &Harness<'static, App>, last: &str, names: &[&str]) -> f32 {
    let end = h.get_all_by_label(last).last().unwrap().rect().right();
    for name in names {
        let right = h.get_by_label(name).rect().right();
        assert!(right <= end + SLACK, "{name}: {right} past {end}");
    }
    end
}

/// `button` stands at the right of `name` and beside its first line, not
/// after its last one.
fn beside(h: &Harness<'static, App>, name: &str, button: &str) {
    let (text, at) = (h.get_by_label(name).rect(), h.get_by_label(button).rect());
    assert!(
        at.left() >= text.right() - SLACK && at.top() <= text.top() + SLACK,
        "{button} at {at} by {name} at {text}"
    );
}

#[test]
fn a_file_with_a_long_name_can_still_be_taken_off() {
    let dir = tempfile::tempdir().unwrap();
    for size in WINDOWS {
        let ends = ["cart.svg", FILE].map(|name| {
            let file = dir.path().join(name);
            std::fs::write(&file, "<svg/>").unwrap();
            let types = vec![typed("INPUT_SHOTS", "files")];
            let (fake, _) = with_release("./publish.sh \"$INPUT_SHOTS\"", types);
            let picker = Picker::default();
            picker.queue(&[&file]);
            let mut h = build(fake, Box::new(picker), size, 1.0, false);
            click(&mut h, "Run Release");
            click(&mut h, "Add files… for Shots");
            let (text, remove) = (
                format!("{name} · 6 bytes"),
                format!("Remove {name} from Shots"),
            );
            beside(&h, &text, &remove);
            end(&h, "Run Release", &[&text, &remove])
        });
        assert_eq!(ends[0], ends[1], "{size:?}");
    }
}

#[test]
fn a_long_path_leaves_new_project_as_wide_as_a_short_one() {
    for size in WINDOWS {
        let ends = ["/srv/shop", FOLDER].map(|folder| {
            let mut h = window(FakeBackend::seeded(), size);
            h.state_mut().view.sheet = Sheet::NewProject {
                name: "shop".into(),
                folder: folder.into(),
            };
            h.run();
            end(&h, "Create project", &[&display_path(Path::new(folder))])
        });
        assert_eq!(ends[0], ends[1], "{size:?}");
    }
}

#[test]
fn settings_keep_the_buttons_after_a_long_path_and_a_long_type_in_sight() {
    for size in WINDOWS {
        let ends = [("/srv", "Ticket"), (FOLDER, TYPE)].map(|(folder, name)| {
            let fake = FakeBackend::seeded();
            fake.update(|s| {
                s.me.projects_folder = folder.into();
                let mut t = ticket();
                t.name = name.into();
                s.me.input_types = vec![t];
            });
            let mut h = window(fake, size);
            click(&mut h, "Settings");
            let path = display_path(Path::new(folder));
            let general = end(&h, "Save settings", &[&path, "Choose folder"]);
            click(&mut h, "Advanced");
            let (edit, remove) = (
                format!("Edit the type {name}"),
                format!("Remove the type {name}"),
            );
            beside(&h, name, &edit);
            (general, end(&h, "Save settings", &[name, &edit, &remove]))
        });
        assert_eq!(ends[0], ends[1], "{size:?}");
    }
}

#[test]
fn computers_with_long_names_can_be_paired_and_unpaired() {
    for size in WINDOWS {
        let ends = ["Attic", COMPUTER].map(|name| {
            let fake = FakeBackend::seeded();
            fake.update(|s| {
                with_older_pairing(s);
                s.discovered[0].name = name.into();
                for p in &mut s.peers {
                    p.peer.name = name.into();
                }
                s.peers.truncate(1);
            });
            let mut h = window(fake, size);
            open_computers(&mut h);
            let buttons = ["Pair", "Pair again with", "Unpair"].map(|b| format!("{b} {name}"));
            end(&h, "Close", &buttons.each_ref().map(String::as_str))
        });
        assert_eq!(ends[0], ends[1], "{size:?}");
    }
}
