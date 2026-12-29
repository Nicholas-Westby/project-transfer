//! What has the keyboard keeps it while the window gets wider or narrower,
//! as Maximize makes it: the bar at its top goes between one row and two,
//! rows wrap, and sheets change their form.

use super::chains::click;
use super::keeps_keyboard::{on, once, page, there};
use crate::ui_support::a11y::{focused_name, name, nodes, takes_focus};
use crate::ui_support::notes::{note, texts};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, SMALLEST, build, remote, sample_preview};
use egui::Key;
use egui_kittest::Harness;
use project_transfer::core::{TransferState, UiState, UpdateState};
use project_transfer::scratchpad::Author;
use project_transfer::ui::App;
use project_transfer::ui::window::draw_buttons;

type H = Harness<'static, App>;

const NARROW: [f32; 2] = [733.0, 480.0];
const LOWEST: [f32; 2] = [450.0, 300.0];

fn busy(s: &mut UiState) {
    page(s);
    remote::offered(s, "op read token");
    s.update = UpdateState::Available("9.9.9".into());
}

fn window(set: fn(&mut UiState), size: [f32; 2]) -> H {
    let fake = FakeBackend::seeded();
    fake.update(set);
    let mut h = build(fake, Box::new(NoPicker), size, 1.0, false);
    draw_buttons(&h.ctx);
    h.run_ok();
    h
}

fn sized(h: &mut H, size: [f32; 2]) {
    h.set_size(size.into());
    h.run_ok();
}

/// The controls of `h` that going from one size to the other, or back,
/// takes the keyboard off. There are `least` to try.
fn lost(h: &mut H, sizes: [[f32; 2]; 2], least: usize) -> Vec<String> {
    let mut lost = Vec::new();
    let mut seen = 0;
    for [from, to] in [sizes, [sizes[1], sizes[0]]] {
        sized(h, from);
        let all = nodes(h);
        let names: Vec<_> = all.iter().filter(|n| takes_focus(n)).map(name).collect();
        for of in names {
            sized(h, from);
            if of.is_empty() || !once(h, &of) || !there(h, &of) {
                continue;
            }
            on(h, &of);
            if focused_name(h) != of {
                continue;
            }
            seen += 1;
            sized(h, to);
            let now = focused_name(h);
            if there(h, &of) && now != of {
                lost.push(format!("{from:?} to {to:?}: {of} -> {now:?}"));
            }
        }
    }
    assert!(seen >= least, "only {seen}");
    lost
}

fn none(lost: &[String]) {
    assert!(lost.is_empty(), "{} lost:\n{}", lost.len(), lost.join("\n"));
}

#[test]
fn on_the_project_page() {
    let mut h = window(busy, SIZE);
    for sizes in [
        [SIZE, SMALLEST],
        [SIZE, NARROW],
        [NARROW, LOWEST],
        [LOWEST, SIZE],
    ] {
        none(&lost(&mut h, sizes, 40));
    }
}

#[test]
fn in_settings() {
    let mut h = window(|_| (), SIZE);
    click(&mut h, "Settings");
    none(&lost(&mut h, [SIZE, LOWEST], 30));
}

#[test]
fn in_the_scratchpad() {
    let notes = |s: &mut UiState| {
        let entry = |n: u128, text: &str| note(n, None, &format!("Bed {n}"), text);
        let links = "https://example.com/mint and https://example.com/basil";
        // One that has versions, which its line over the text leads to.
        let mut first = entry(1, "https://example.com/mint");
        first.write(Author::User, texts("Bed 1", links), vec![], 1);
        s.scratchpad = vec![first, entry(2, "Peas")].into();
    };
    let mut h = window(notes, SIZE);
    click(&mut h, "Scratchpad (2)");
    none(&lost(&mut h, [SIZE, LOWEST], 14));
    click(&mut h, "Versions (2)");
    none(&lost(&mut h, [SIZE, LOWEST], 6));
}

#[test]
fn in_a_preview() {
    let preview = |s: &mut UiState| s.transfer = TransferState::Ready(sample_preview(s));
    let mut h = window(preview, SIZE);
    none(&lost(&mut h, [SIZE, LOWEST], 14));
}

#[test]
fn with_several_projects_ticked() {
    let mut h = window(|_| (), SIZE);
    click(&mut h, "Select");
    none(&lost(&mut h, [SIZE, LOWEST], 14));
}

/// The button that opened a sheet gets the keyboard back from it.
#[test]
fn a_sheet_gives_it_back_in_a_window_of_another_size() {
    for (from, to) in [(SIZE, NARROW), (LOWEST, SIZE)] {
        for of in ["Settings", "Help"] {
            let mut h = window(|_| (), from);
            on(&mut h, of);
            h.key_press(Key::Enter);
            h.run_ok();
            assert_ne!(focused_name(&h), of);
            sized(&mut h, to);
            h.key_press(Key::Escape);
            h.run_ok();
            assert_eq!(focused_name(&h), of, "{from:?} to {to:?}");
        }
    }
}
