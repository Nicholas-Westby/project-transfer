//! The sheet that asks for approval of another computer's run shows what
//! that computer supplies once its user wants to see it: each value and
//! each file under its input, called as a run sheet calls it.

use crate::ui_support::FakeBackend;
use crate::ui_support::remote::DESKTOP;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{By, NodeT, Queryable};
use project_transfer::core::{Approval, Given, Supplied};
use project_transfer::ui::App;

type H = Harness<'static, App>;

fn value(name: &str, value: &str) -> Supplied {
    Supplied {
        name: name.into(),
        given: Given::Value(value.into()),
    }
}

fn files(name: &str, all: &[(&str, u64)]) -> Supplied {
    let all = all.iter().map(|(name, size)| (name.to_string(), *size));
    Supplied {
        name: name.into(),
        given: Given::Files(all.collect()),
    }
}

/// The sheet with `supplied` shown.
fn shown(supplied: Vec<Supplied>) -> H {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let p = &s.projects[0];
        let mut ask = Approval::new(DESKTOP, "Desktop Swift Heron", p, &p.commands[1]);
        ask.supplied = supplied;
        s.approvals.push(ask.into());
    });
    let mut h = crate::ui_support::ui_harness(fake);
    h.get_by_label("Show input values and file names").click();
    h.run_ok();
    h
}

/// The words in the frame headed `input`.
fn framed(h: &H, input: &str) -> Vec<String> {
    let frame = h.get(By::new().role(Role::Group).label(input));
    let words = frame.query_all_by_role(Role::Label);
    let said = words.filter_map(|w| w.accesskit_node().value());
    said.filter(|w| w != input).collect()
}

#[test]
fn each_value_and_file_stands_under_its_input() {
    let h = shown(vec![
        value("Host of step 1", "10.0.0.7"),
        files("Report of step 4", &[("notes for the release.md", 28)]),
        files(
            "Shots of step 5",
            &[("login.png", 25_600), ("home.png", 900)],
        ),
    ]);
    h.get_by_label("Desktop Swift Heron supplies 3 inputs, with 3 files.");
    assert_eq!(framed(&h, "Host of step 1"), ["10.0.0.7"]);
    assert_eq!(
        framed(&h, "Report of step 4"),
        ["notes for the release.md · 28 bytes"]
    );
    assert_eq!(
        framed(&h, "Shots of step 5"),
        ["login.png · 25.6 KB", "home.png · 900 bytes"]
    );
}

/// The app's own words, so out of the frames the other computer's go in.
#[test]
fn an_input_left_empty_says_so() {
    let h = shown(vec![value("Notes", ""), files("Shots", &[])]);
    h.get_by_label("Desktop Swift Heron supplies 2 inputs.");
    h.get_by_label("Notes: left empty");
    h.get_by_label("Shots: no files");
    let frames = h.query_all(By::new().role(Role::Group).label("Notes"));
    assert_eq!(frames.count(), 0);
}

/// A second line could read as another input with another value.
#[test]
fn a_value_cannot_pass_for_another_input() {
    let h = shown(vec![value("Notes", "fine\nHost: 10.0.0.9")]);
    h.get_by_label("Desktop Swift Heron supplies 1 input.");
    assert_eq!(framed(&h, "Notes"), ["fine\nHost: 10.0.0.9"]);
}
