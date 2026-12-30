//! The sheet that asks for approval of a run for another computer: as it
//! opens, and with what that computer supplies shown, each value and file
//! under its input. `UI_SHOTS_ONLY=16-approval` renders only these.

use super::{FakeBackend, shot, shot_at};
use crate::ui_support::chains;
use crate::ui_support::remote::DESKTOP;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Approval, Given, Supplied};
use project_transfer::model::{TextSize, ThemeChoice};
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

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

/// Desktop Swift Heron asks to run the chain `Prepare workspace`, with
/// values and files as for steps that take them.
fn release(theme: ThemeChoice, size: TextSize) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        (s.me.theme, s.me.text_size) = (theme, size);
        let id = chains::with_plain(s);
        let p = &s.projects[0];
        let c = p.commands.iter().find(|c| c.id == id).unwrap();
        let steps = c.chain.as_ref().and_then(|c| c.filled(&s.projects, p).ok());
        let ask = Approval::new(DESKTOP, "Desktop Swift Heron", p, c);
        let mut ask = ask.with_steps(steps.as_ref());
        ask.supplied = vec![
            value("Server of step 1", "10.0.0.7"),
            value(
                "Notes of step 2",
                "Moves the garden to the new server.\nTell the others once it is up.",
            ),
            files("Report of step 2", &[("release-notes.md", 2_840)]),
            files(
                "Shots of step 2",
                &[("login.png", 214_300), ("home page.png", 198_100)],
            ),
            value("Reviewer of step 2", ""),
        ];
        s.approvals.push(ask.into());
    });
    fake
}

fn show(h: &mut Harness<'static, App>) {
    h.get_by_label("Show input values and file names")
        .click_accesskit();
}

pub fn all(dir: &Path) {
    let asks = FakeBackend::seeded();
    asks.update(|s| {
        let p = &s.projects[0];
        let mut ask = Approval::new(s.peers[0].peer.id, "Laptop", p, &p.commands[0]);
        ask.supplied = vec![value("Version", "1.0")];
        s.approvals.push(ask.into());
    });
    shot(dir, "16-approval", asks, |_| {});
    let usual = TextSize::default();
    let dark = release(ThemeChoice::Dark, usual);
    shot(dir, "16-approval-inputs", dark, show);
    let light = release(ThemeChoice::Light, usual);
    shot(dir, "16-approval-inputs-light", light, show);
    let large = release(ThemeChoice::Dark, TextSize(150));
    shot_at(
        dir,
        "16-approval-inputs-small",
        large,
        crate::ui_support::SMALLEST,
        |h| {
            show(h);
            h.run_steps(4);
            h.get_by_label("release-notes.md · 2.8 KB").scroll_to_me();
        },
    );
}
