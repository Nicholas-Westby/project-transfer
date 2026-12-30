//! The sheet that asks for approval of a run for another computer: as it
//! opens, and with what that computer supplies shown, each value and file
//! under its input, closed and open. `UI_SHOTS_ONLY=16-approval` renders
//! only these.

use super::{FakeBackend, SIZE, shot, shot_at};
use crate::ui_support::remote::DESKTOP;
use crate::ui_support::{SMALLEST, chains, run_files};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Approval, Given, Supplied};
use project_transfer::model::{TextSize, ThemeChoice};
use project_transfer::run_files::Previews;
use project_transfer::ui::{App, Backend};
use std::path::{Path, PathBuf};
use std::sync::Arc;

type Window = Harness<'static, App>;

fn value(name: &str, value: &str) -> Supplied {
    Supplied {
        name: name.into(),
        given: Given::Value(value.into()),
    }
}

/// Desktop Swift Heron asks to run the chain `Prepare workspace`, with
/// `supplied` for its steps.
fn asks(theme: ThemeChoice, size: TextSize, supplied: Vec<Supplied>) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        (s.me.theme, s.me.text_size) = (theme, size);
        let id = chains::with_plain(s);
        let p = &s.projects[0];
        let c = p.commands.iter().find(|c| c.id == id).unwrap();
        let steps = c.chain.as_ref().and_then(|c| c.filled(&s.projects, p).ok());
        let ask = Approval::new(DESKTOP, "Desktop Swift Heron", p, c);
        let mut ask = ask.with_steps(steps.as_ref());
        ask.supplied = supplied;
        s.approvals.push(ask.into());
    });
    fake
}

/// Values and files as for steps that take them.
fn release(files: &[PathBuf; 5]) -> Vec<Supplied> {
    vec![
        value("Server of step 1", "10.0.0.7"),
        value(
            "Notes of step 2",
            "Moves the garden to the new server.\nTell the others once it is up.",
        ),
        run_files::supplied("Report of step 2", &files[..1]),
        run_files::supplied("Shots of step 2", &files[1..]),
        value("Reviewer of step 2", ""),
    ]
}

fn show(h: &mut Window, previews: &Previews) {
    h.get_by_label("Show input values and files")
        .click_accesskit();
    run_files::until_read(h, previews);
}

fn open(h: &mut Window, previews: &Previews, file: &str) {
    h.get_by_label_contains(&format!("View {file}"))
        .click_accesskit();
    run_files::until_read(h, previews);
}

pub fn all(dir: &Path) {
    let asked = FakeBackend::seeded();
    asked.update(|s| {
        let p = &s.projects[0];
        let mut ask = Approval::new(s.peers[0].peer.id, "Laptop", p, &p.commands[0]);
        ask.supplied = vec![value("Version", "1.0")];
        s.approvals.push(ask.into());
    });
    shot(dir, "16-approval", asked, |_| {});
    let files = run_files::release();
    let usual = TextSize::default();
    for (name, theme) in [
        ("16-approval-inputs", ThemeChoice::Dark),
        ("16-approval-inputs-light", ThemeChoice::Light),
    ] {
        let fake = asks(theme, usual, release(&files));
        let previews = fake.snapshot().previews;
        shot_at(dir, name, fake, [SIZE[0], 980.0], |h| show(h, &previews));
    }
    for (name, theme, file) in [
        ("16-approval-text", ThemeChoice::Dark, "release-notes.md"),
        (
            "16-approval-text-light",
            ThemeChoice::Light,
            "release-notes.md",
        ),
        ("16-approval-picture", ThemeChoice::Dark, "login-error.png"),
        (
            "16-approval-picture-light",
            ThemeChoice::Light,
            "login-error.png",
        ),
    ] {
        let fake = asks(theme, usual, release(&files));
        let previews = fake.snapshot().previews;
        shot_at(dir, name, fake, [SIZE[0], 1100.0], |h| {
            show(h, &previews);
            open(h, &previews, file);
            h.get_by_label_contains(&format!("Hide {file}"))
                .scroll_to_me();
        });
    }
    // With more to look through than the window has room for, the time that
    // is left stays in sight.
    for (name, theme, size) in [
        ("16-approval-long", ThemeChoice::Dark, SIZE),
        ("16-approval-long-light", ThemeChoice::Light, SMALLEST),
    ] {
        let fake = asks(theme, usual, release(&files));
        let previews = fake.snapshot().previews;
        shot_at(dir, name, fake, size, |h| {
            show(h, &previews);
            open(h, &previews, "login.png");
        });
    }
    // One short text shows without being asked for.
    let script = "#!/bin/sh\n# Runs on the server.\nrm -rf ./old\n./publish.sh --to \"$1\"\n";
    let script = run_files::write(&run_files::folder(), "publish.sh", script.as_bytes());
    let one = vec![
        value("Server of step 1", "10.0.0.7"),
        run_files::supplied("Script of step 2", &[script]),
    ];
    let fake = asks(ThemeChoice::Dark, usual, one);
    let previews = fake.snapshot().previews;
    shot_at(dir, "16-approval-alone", fake, [SIZE[0], 860.0], |h| {
        show(h, &previews)
    });
    for (name, size) in [
        ("16-approval-inputs-small", TextSize(150)),
        ("16-approval-inputs-smallest", TextSize(200)),
    ] {
        let fake = asks(ThemeChoice::Dark, size, release(&files));
        let previews = fake.snapshot().previews;
        shot_at(dir, name, fake, SMALLEST, |h| {
            show(h, &previews);
            h.get_by_label_contains("View login.png").scroll_to_me();
            run_files::until_read(h, &previews);
        });
    }
}
