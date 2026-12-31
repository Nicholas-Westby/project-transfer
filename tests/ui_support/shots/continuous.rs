//! Continuous push and pull: the bar that says what is on, the commands'
//! rows and the sheet that sets one.

use super::FakeBackend;
use super::small::SIZES;
use crate::ui_support::continuous::{pull, push, seeded, theirs, turn_on};
use crate::ui_support::remote::LAPTOP;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{OnNow, Ongoing, UiState};
use project_transfer::model::{CommandView, Direction, TextSize, ThemeChoice};
use project_transfer::remote_commands::Continuous;
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

type Window = Harness<'static, App>;

/// A window tall enough to show a project's commands.
fn tall(dir: &Path, name: &str, fake: Arc<FakeBackend>, setup: impl FnOnce(&mut Window)) {
    super::shot_at(dir, name, fake, [1100.0, 1240.0], setup);
}

/// Four that are on at once, one of them with something in its way.
fn four(s: &mut UiState) {
    turn_on(s, push());
    turn_on(s, Ongoing { left: 1, ..pull() });
    let more = [theirs(s, 1, Direction::Push), theirs(s, 1, Direction::Pull)];
    more.into_iter().for_each(|on| turn_on(s, on));
}

fn five(s: &mut UiState) {
    four(s);
    let on = theirs(s, 0, Direction::Pull);
    turn_on(s, on);
}

fn add(h: &mut Window, kind: &str) {
    h.get_by_label("Add command").click_accesskit();
    h.run_ok();
    h.get_by_label("Built-in commands").click_accesskit();
    h.run_ok();
    h.get_by_label(kind).click_accesskit();
    h.run_ok();
}

pub fn all(dir: &Path) {
    let none = |_: &mut Window| {};
    let one = |s: &mut UiState| turn_on(s, push());
    tall(dir, "90-continuous-on", seeded(one), none);
    tall(dir, "90b-continuous-off", seeded(|_| {}), none);
    let light = seeded(one);
    light.update(|s| s.me.theme = ThemeChoice::Light);
    tall(dir, "90c-continuous-on-light", light, none);
    let f = seeded(|s| {
        let set = Continuous::of(&s.projects[0].commands[2]).expect("the push");
        let nobody = Continuous { with: None, ..set };
        nobody.set(&mut s.projects[0].commands[2]);
    });
    tall(dir, "90d-continuous-nobody", f, none);
    let f = seeded(|s| {
        turn_on(s, push());
        s.me.command_view = CommandView::Compact;
    });
    tall(dir, "90e-continuous-compact", f, none);

    // What stands in the way of one.
    let moving = OnNow::Moving {
        files: 12_000,
        percent: Some(61),
    };
    let ways = [
        ("offline", OnNow::Offline, 0, 0),
        ("away", OnNow::Away, 0, 0),
        ("left-alone", OnNow::Waiting, 2, 0),
        ("tried-again", OnNow::Waiting, 1, 1),
        ("moving", moving, 0, 0),
        ("queues", OnNow::Queues, 0, 0),
        ("gives-way", OnNow::GivesWay, 0, 0),
    ];
    for (name, now, left, stuck) in ways {
        let f = seeded(|s| {
            let on = Ongoing {
                now,
                left,
                stuck,
                ..push()
            };
            turn_on(s, on);
        });
        super::shot(dir, &format!("91-continuous-{name}"), f, none);
    }

    // Another computer's, and several.
    let f = seeded(|s| {
        let on = theirs(s, 1, Direction::Push);
        turn_on(s, on);
    });
    super::shot(dir, "92-continuous-theirs", f, none);
    super::shot(dir, "92b-continuous-four", seeded(four), none);
    super::shot(dir, "92c-continuous-five", seeded(five), none);
    super::shot(dir, "92d-continuous-all", seeded(five), |h| {
        h.get_by_label("Show all continuous transfers")
            .click_accesskit();
    });
    let f = seeded(four);
    super::shot(dir, "92e-continuous-home", f, |h| {
        h.get_by_label("Home").click_accesskit();
    });
    let f = seeded(four);
    f.update(|s| s.me.theme = ThemeChoice::Light);
    super::shot(dir, "92f-continuous-home-light", f, |h| {
        h.get_by_label("Home").click_accesskit();
    });

    // The sheet that adds one, and the one that changes it.
    tall(dir, "93-continuous-add", FakeBackend::seeded(), |h| {
        add(h, "Continuous push");
    });
    tall(dir, "93b-continuous-add-has-it", seeded(|_| {}), |h| {
        add(h, "Continuous push");
        h.get_by_label("Desktop Swift Heron").click_accesskit();
    });
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.me.theme = ThemeChoice::Light;
        s.peers.retain(|p| p.peer.id == LAPTOP);
        s.peers[0].peer.granted.may_pull_from_me = false;
        s.selected_peer = Some(LAPTOP);
    });
    tall(dir, "93c-continuous-add-pull-light", f, |h| {
        add(h, "Continuous pull");
        h.get_by_label("Only when I stop it").click_accesskit();
    });
    tall(dir, "93d-continuous-edit", seeded(one), |h| {
        h.get_by_label("Edit Continuous push to Desktop Swift Heron")
            .click_accesskit();
        h.run_ok();
        h.get_by_label("Laptop Quiet Finch").click_accesskit();
    });
    tall(dir, "93e-continuous-delete", seeded(one), |h| {
        h.get_by_label("Delete Continuous push to Desktop Swift Heron")
            .click_accesskit();
    });

    for (tag, size) in SIZES {
        super::shot_at(
            dir,
            &format!("94-continuous-{tag}"),
            seeded(one),
            size,
            none,
        );
        let f = seeded(four);
        let name = format!("94b-continuous-four-{tag}");
        super::shot_at(dir, &name, f, size, none);
        let name = format!("94c-continuous-add-{tag}");
        super::shot_at(dir, &name, FakeBackend::seeded(), size, |h| {
            add(h, "Continuous push");
        });
    }
    super::shot_at(
        dir,
        "94e-continuous-four-open-450x300",
        seeded(four),
        [450.0, 300.0],
        |h| {
            h.get_by_label("Show all continuous transfers")
                .click_accesskit();
        },
    );
    // Where the usual window has room for all in one row, and one more.
    super::shot_at(
        dir,
        "94f-continuous-wide",
        seeded(four),
        [1600.0, 900.0],
        none,
    );
    let f = seeded(four);
    f.update(|s| s.me.text_size = TextSize(200));
    super::shot(dir, "94d-continuous-text-200", f, none);
}
