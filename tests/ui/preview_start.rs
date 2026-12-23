//! No arrow takes the keyboard to the button that starts a transfer. One
//! pressed to move through the lists would, and Enter after it copy and
//! delete files. Tab reaches the button, and so does a screen reader.

use crate::ui_support::a11y::focused_name;
use crate::ui_support::batch::push_batch;
use crate::ui_support::preview::{H, button, press, preview, stops};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::{Key, vec2};
use project_transfer::core::TransferState;
use project_transfer::manifest::Change;

const ARROWS: [Key; 4] = [
    Key::ArrowUp,
    Key::ArrowDown,
    Key::ArrowLeft,
    Key::ArrowRight,
];

/// Presses each arrow at every other stop of the sheet that `open` opens,
/// anew for each, as an arrow can open or shut a list.
fn none_leads_to(start: &str, open: impl Fn() -> H) {
    let stops = stops(&mut open());
    for from in stops.iter().filter(|s| *s != start) {
        for key in ARROWS {
            let mut h = open();
            for _ in 0..=stops.len() {
                if focused_name(&h) == *from {
                    break;
                }
                press(&mut h, Key::Tab);
            }
            assert_eq!(focused_name(&h), *from);
            for time in 1..=2 {
                press(&mut h, key);
                assert_ne!(focused_name(&h), start, "{key:?} from {from}, {time}");
            }
            // Asked for by a screen reader, it has the keyboard even then.
            button(&h, start).focus();
            h.run();
            assert_eq!(focused_name(&h), start);
        }
    }
    assert!(stops.iter().any(|s| s == start), "{stops:?}");
}

/// A first push only adds files, and their list is shut at first. So
/// nothing stands between the buttons over it and the one that starts.
#[test]
fn none_where_every_list_is_shut() {
    for size in [None, Some(vec2(640., 480.))] {
        none_leads_to("Push 4 file changes to Desktop Swift Heron", || {
            let (_, mut h) = preview(|p| {
                for f in &mut p.folders {
                    f.plan.changes.retain(|c| matches!(c, Change::Add(_)));
                }
            });
            if let Some(size) = size {
                h.set_size(size);
                h.run();
            }
            h
        });
    }
}

#[test]
fn none_where_lists_are_open() {
    none_leads_to("Push 319 file changes to Desktop Swift Heron", || {
        preview(|_| {}).1
    });
}

#[test]
fn none_in_the_preview_of_several_projects() {
    none_leads_to("Push 319 file changes to Desktop Swift Heron", || {
        let fake = FakeBackend::seeded();
        fake.update(|s| s.transfer = TransferState::Batch(push_batch(s)));
        ui_harness(fake)
    });
}
