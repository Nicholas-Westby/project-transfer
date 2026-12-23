//! New messages wait without interrupting an editor. These tests send
//! preview actions to a fake backend and never open an audio device.

use crate::ui_support::{FakeBackend, ui_harness};
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::model::AwaySounds;
use project_transfer::notifications::{Kind, Notification, Preferences, Received, Sound};
use project_transfer::ui::{Backend, Sheet};
use uuid::Uuid;

fn arrive(fake: &FakeBackend, kind: Kind, subject: &str) -> Uuid {
    let id = Uuid::new_v4();
    fake.update(|s| {
        let item = Received {
            id,
            from: s.peers[0].peer.id,
            name: "Desk".into(),
            at_ms: crate::ui_support::seed::now_ms(),
            note: Notification {
                kind,
                subject: subject.into(),
                message: "First line\nSecond line".into(),
            },
        };
        std::sync::Arc::make_mut(&mut s.notifications).insert(0, item);
    });
    id
}

#[test]
fn no_interruption_then_review_in_order_and_dismiss_only_what_was_visible() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Settings").click();
    h.run_ok();
    let old = arrive(&fake, Kind::Urgent, "Needs review");
    h.run_ok();
    assert!(matches!(h.state().view.sheet, Sheet::Settings(_)));
    h.key_press(egui::Key::Escape);
    h.run_ok();
    h.get_by_label("Notifications (1) · Urgent").click();
    h.run_ok();
    h.get_by_label("Needs review");
    h.get_by_label("First line\nSecond line");
    let new = arrive(&fake, Kind::Info, "Update");
    h.run_ok();
    h.get_by_label("Update");
    h.get_by_label("Dismiss notification 2 from Desk")
        .click_accesskit();
    h.run_ok();
    assert_eq!(
        fake.actions(),
        vec![Action::DismissNotifications(vec![old])]
    );
    h.get_by_label("Dismiss all").click_accesskit();
    h.run_ok();
    assert_eq!(
        fake.actions().last(),
        Some(&Action::DismissNotifications(vec![new, old]))
    );
    fake.update(|s| s.notifications = Default::default());
    h.run_ok();
    assert_eq!(h.state().view.sheet, Sheet::None);
    assert!(h.query_by_label_contains("Notifications (").is_none());
}

/// The level is about every sound: it shows also where notifications are
/// off, and goes only with the sounds themselves.
#[test]
fn what_is_heard_from_another_window_is_a_choice_of_three() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    let click = |h: &mut egui_kittest::Harness<'static, project_transfer::ui::App>, name: &str| {
        h.get_by_label(name).click_accesskit();
        h.run_ok();
    };
    click(&mut h, "Settings");
    click(&mut h, "Let paired computers send notifications");
    for (level, says) in [
        ("No sound", "Sounds play only while this window is in front"),
        ("Every sound", "Also while this window is minimized"),
        (
            "Urgent only",
            "Urgent notifications, runs that need your approval",
        ),
    ] {
        click(&mut h, level);
        h.get_by_label_contains(says);
    }
    click(&mut h, "Mute all sounds");
    assert!(h.query_by_label("Urgent only").is_none());
    click(&mut h, "Mute all sounds");
    click(&mut h, "Let paired computers send notifications");
    click(&mut h, "Save settings");
    let chosen = Action::SetAwaySounds(AwaySounds::Urgent);
    assert_eq!(fake.actions(), vec![chosen]);
}

#[test]
fn preview_uses_the_draft_and_saving_keeps_the_chosen_style() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    let click = |h: &mut egui_kittest::Harness<'static, project_transfer::ui::App>, name: &str| {
        h.get_by_label(name).click_accesskit();
        h.run_ok();
    };
    click(&mut h, "Settings");
    click(&mut h, "Info sound preview");
    click(&mut h, "Silent");
    assert!(h.query_by_label("Info sound preview").is_none());
    click(&mut h, "Spoken labels");
    click(&mut h, "Urgent sound preview");
    click(&mut h, "Mute all sounds");
    assert!(h.query_by_label("Urgent sound preview").is_none());
    click(&mut h, "Mute all sounds");
    click(&mut h, "Let paired computers send notifications");
    assert!(h.query_by_label("Success sound preview").is_none());
    click(&mut h, "Let paired computers send notifications");
    assert_eq!(fake.snapshot().me.notifications, Preferences::default());
    click(&mut h, "Save settings");
    assert_eq!(
        fake.actions(),
        vec![
            Action::PreviewNotification(Sound::Chimes, Kind::Info),
            Action::PreviewNotification(Sound::Spoken, Kind::Urgent),
            Action::SetNotifications(Preferences {
                enabled: true,
                sound: Sound::Spoken
            }),
        ]
    );
}
