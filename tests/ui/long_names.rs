//! A long name or path goes on to more lines in its sheet. In a row a
//! label stays on one line unless told, so the button after it was pushed
//! out of sight, and the sheet grew too wide or scrolled sideways.

use super::file_inputs::Picker;
use crate::ui_support::a11y::{inside, name as name_of, nodes, takes_focus};
use crate::ui_support::typed::{ticket, typed, with_release};
use crate::ui_support::with_older_pairing;
use crate::ui_support::{FakeBackend, NoPicker, SIZE, SMALLEST, build, open_computers, remote};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::ui::widgets::display_path;
use project_transfer::ui::window::draw_buttons;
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

const PROJECT: &str = "Shop front for the Orchard Company with the checkout page redesigned";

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
            let remove = format!("Remove {name} from Shots");
            let (text, at) = (h.get_by_label(name).rect(), h.get_by_label(&remove).rect());
            assert!(
                at.left() >= text.right() - SLACK,
                "{remove} at {at} by {name} at {text}"
            );
            (end(&h, "Run Release", &[name, &remove]), at)
        });
        // The button too is where it is for a short name, and not after the
        // last line of a long one.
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

/// Adds to `out` the controls of the bar that don't show whole.
fn past_the_edge(h: &Harness<'static, App>, out: &mut Vec<String>) {
    let screen = h.ctx.content_rect();
    let under = h.get_by_label("Projects").rect().top();
    let all = nodes(h).into_iter().filter(takes_focus);
    for n in all.filter(|n| n.rect().bottom() < under) {
        if !screen.expand(SLACK).contains_rect(n.rect()) {
            let (of, at, size) = (name_of(&n), n.rect(), screen.size());
            out.push(format!("{of:.40} at {at:?} in {size}"));
        }
    }
}

/// The names stand in the bar at the top, before Settings and Help and,
/// but on a Mac, the window's own buttons.
#[test]
fn the_bar_keeps_every_button_in_sight_beside_long_names() {
    let sizes = [
        SIZE,
        SMALLEST,
        [733., 480.],
        [600., 400.],
        [550., 360.],
        [450., 300.],
    ];
    let mut out = Vec::new();
    for size in sizes {
        for name in ["Desk", "Study Virtual Machine Mighty Tiger", COMPUTER] {
            for own_buttons in [false, true] {
                let fake = FakeBackend::seeded();
                fake.update(|s| {
                    s.me.name = name.into();
                    s.peers[0].peer.name = name.into();
                    remote::offered(s, "op read token");
                });
                let mut h = window(fake, size);
                if own_buttons {
                    draw_buttons(&h.ctx);
                }
                h.run_ok();
                past_the_edge(&h, &mut out);
                // Nor beside the field for a new name.
                click(&mut h, &format!("{name}, rename this computer"));
                past_the_edge(&h, &mut out);
            }
        }
    }
    assert!(
        out.is_empty(),
        "{} out of sight:\n{}",
        out.len(),
        out.join("\n")
    );
}

#[test]
fn a_name_the_bar_cuts_short_shows_whole_under_the_pointer() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.peers[0].peer.name = COMPUTER.into());
    let shown = |h: &Harness<'static, App>| h.query_all_by_label(COMPUTER).count();
    for (size, short) in [(SIZE, false), ([450., 300.], true)] {
        let mut h = window(fake.clone(), size);
        h.run_ok();
        let before = shown(&h);
        h.get_by_label(&format!("{COMPUTER}, choose a computer"))
            .hover();
        h.run_ok();
        assert_eq!(shown(&h) > before, short, "{size:?}");
    }
}

/// This computer's name and a project's are cut where they stand. The tip
/// that says how to change one has the whole of it then.
#[test]
fn a_title_cut_short_is_read_whole_with_the_keyboard_too() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.me.name = COMPUTER.into();
        s.projects[0].name = PROJECT.into();
    });
    for (size, short) in [([1500., 720.], false), ([450., 300.], true)] {
        let mut h = window(fake.clone(), size);
        h.run_ok();
        for (whole, does) in [
            (COMPUTER, "rename this computer"),
            (PROJECT, "rename project"),
        ] {
            let called = format!("{whole}, {does}");
            let title = h.get_by_label(&called);
            let said = title.accesskit_node().description().unwrap_or_default();
            assert!(said.contains("press Enter to rename"), "{size:?}: {said:?}");
            assert_eq!(said.starts_with(whole), short, "{size:?}: {said:?}");
            title.focus();
            h.run_ok();
            h.get_by_label(&said);
        }
    }
}

/// Text goes up to 500 percent, which leaves the smallest window less room
/// than the bar's buttons take.
#[test]
fn the_bar_draws_with_text_as_large_as_it_goes() {
    for percent in [200., 250., 300., 350., 400., 450., 500.] {
        for own_buttons in [false, true] {
            let fake = FakeBackend::seeded();
            fake.update(|s| s.me.name = COMPUTER.into());
            let mut h = window(fake, SMALLEST.map(|side| side * 100. / percent));
            if own_buttons {
                draw_buttons(&h.ctx);
            }
            h.run_ok();
            h.get_by_label("Settings");
        }
    }
}

#[test]
fn the_menu_of_computers_keeps_a_long_name_and_its_status_in_the_window() {
    let mut out = Vec::new();
    for size in [SIZE, SMALLEST, [600., 400.], [450., 300.]] {
        for online in [true, false] {
            let fake = FakeBackend::seeded();
            fake.update(|s| {
                remote::offered(s, "op read token");
                for p in &mut s.peers {
                    p.peer.name = COMPUTER.into();
                    p.online = online;
                }
            });
            let mut h = window(fake, size);
            h.run_ok();
            click(&mut h, &format!("{COMPUTER}, choose a computer"));
            let screen = h.ctx.content_rect();
            let mut seen = 0;
            for n in nodes(&h).iter().filter(|n| inside(n, Role::Menu)) {
                let Some(at) = n.accesskit_node().bounding_box() else {
                    continue;
                };
                seen += 1;
                if at.x0 < 0. || at.x1 > f64::from(screen.right() + SLACK) {
                    let (of, to) = (name_of(n), at.x1);
                    out.push(format!("{size:?}, online {online}: {of:.30} to {to:.0}"));
                }
            }
            assert!(seen > 6, "only {seen} at {size:?}");
        }
    }
    assert!(
        out.is_empty(),
        "{} out of sight:\n{}",
        out.len(),
        out.join("\n")
    );
}
