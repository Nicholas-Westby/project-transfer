//! The compact view of the commands: the project's own list and the sheet
//! that lists a computer's, folded and with a command open. And the rows of
//! both lists in the whole view, where they have little room.

use super::{FakeBackend, shot, shot_at};
use crate::ui_support::compact::{PULL, compact, crowded, ended};
use crate::ui_support::remote;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{RunStatus, UiState};
use project_transfer::model::{TextSize, ThemeChoice};
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

type Window = Harness<'static, App>;

/// How a narrow window opens the list of a computer's commands.
const FROM_MENU: [&str; 2] = [
    "Desktop Swift Heron, choose a computer",
    "Remote commands on Desktop Swift Heron…",
];

/// Tall enough to show a project's commands.
const TALL: [f32; 2] = [1100.0, 1040.0];

/// A window whose list has no room for much.
const NARROW: [f32; 2] = [560.0, 1040.0];

fn with(set: impl FnOnce(&mut UiState)) -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| {
        compact(s);
        set(s);
    });
    f
}

fn choose(h: &mut Window, names: &[&str]) {
    for name in names {
        h.get_by_label(name).click_accesskit();
        h.run_ok();
    }
}

pub fn all(dir: &Path) {
    let open = ["API token · Desktop Swift Heron", "Fetch dependencies"];
    shot_at(dir, "39-compact", with(|_| ()), TALL, |_| {});
    shot_at(dir, "39b-compact-open", with(|_| ()), TALL, |h| {
        choose(h, &open);
        h.get_by_label(PULL).hover();
    });
    let light = with(|s| s.me.theme = ThemeChoice::Light);
    shot_at(dir, "39c-compact-open-light", light, TALL, |h| {
        choose(h, &open);
        h.get_by_label("Backup").focus();
    });
    let long = with(|s| {
        let c = &mut s.projects[0].commands[0];
        c.label = "Install the git hooks and check that each of them runs on this computer".into();
    });
    shot_at(dir, "39d-compact-narrow", long, NARROW, |h| {
        choose(h, &open[1..]);
        h.get_by_label("Backup").scroll_to_me();
    });
    let large = with(|s| s.me.text_size = TextSize(150));
    shot_at(dir, "39e-compact-text-150", large, TALL, |h| {
        choose(h, &open[1..]);
        h.get_by_label("Backup").scroll_to_me();
    });
    shot_at(dir, "39k-compact-ended", with(ended), TALL, |_| {});
    let light = with(|s| {
        ended(s);
        s.me.theme = ThemeChoice::Light;
        s.me.text_size = TextSize(150);
    });
    shot_at(dir, "39l-compact-ended-light-150", light, TALL, |h| {
        h.get_by_label("Backup").scroll_to_me();
    });
    // Signs in place of the words on runs.
    shot_at(dir, "39o-compact-ended-narrow", with(ended), NARROW, |h| {
        h.get_by_label("Backup").scroll_to_me();
    });
    let sheet = |s: &mut UiState| {
        remote::token_run(s, &["tok_live"], RunStatus::Running);
    };
    shot(dir, "39f-compact-remote-list", with(sheet), |h| {
        choose(h, &["2 remote commands", "Tail logs in ops"]);
    });
    shot_at(
        dir,
        "39g-compact-remote-list-narrow",
        with(sheet),
        [450.0, 600.0],
        |h| choose(h, &FROM_MENU),
    );
    // As wide as the smallest window.
    for (name, size, height) in [
        ("39h-rows-text-125", 125, 1700.0),
        ("39i-rows-text-150", 150, 2500.0),
    ] {
        let f = FakeBackend::seeded();
        f.update(|s| {
            crowded(s);
            s.me.text_size = TextSize(size);
        });
        shot_at(dir, name, f, [900.0, height], |_| {});
    }
    let f = FakeBackend::seeded();
    f.update(|s| {
        crowded(s);
        s.me.text_size = TextSize(150);
    });
    shot_at(dir, "39j-remote-rows-text-150", f, [900.0, 900.0], |h| {
        choose(h, &FROM_MENU);
    });
}
