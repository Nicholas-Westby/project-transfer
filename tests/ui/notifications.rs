//! New messages wait without interrupting an editor. These tests send
//! preview actions to a fake backend and never open an audio device.

use crate::ui_support::a11y::focused_name;
use crate::ui_support::{FakeBackend, ui_harness};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::model::AwaySounds;
use project_transfer::notifications::{Kind, Notification, Preferences, Received, Sound};
use project_transfer::ui::{App, Backend, Sheet};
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

/// It stays with the message, which the new one gives another number, and
/// doesn't go to the button that dismisses the new one unread.
#[test]
fn a_message_that_arrives_leaves_the_keyboard_where_it_is() {
    let fake = FakeBackend::seeded();
    let mut h = opened(&fake, 2);
    h.get_by_label("Dismiss notification 1 from Desk").focus();
    h.run_ok();
    arrive(&fake, Kind::Info, "Another");
    h.run_ok();
    assert_eq!(focused_name(&h), "Dismiss notification 2 from Desk");
}

/// The next message moves up in place of the one that was dismissed, and
/// a second press right after the first one doesn't dismiss it unread.
#[test]
fn dismissing_by_key_goes_on_to_the_next_message() {
    let fake = FakeBackend::seeded();
    let mut h = opened(&fake, 3);
    h.get_by_label("Dismiss notification 2 from Desk").focus();
    h.run_ok();
    for next in [2, 1] {
        let (shown, asked) = (fake.snapshot().notifications, fake.actions().len());
        h.key_press(egui::Key::Enter);
        h.run_ok();
        let gone = Action::DismissNotifications(vec![shown[1].id]);
        assert_eq!(fake.actions()[asked..], [gone]);
        fake.update(|s| {
            std::sync::Arc::make_mut(&mut s.notifications).remove(1);
        });
        h.run_ok();
        let next = format!("Dismiss notification {next} from Desk");
        assert_eq!(focused_name(&h), next);
    }
}

/// Enter pressed twice on the button that opens the messages.
#[test]
fn no_message_is_dismissed_unread_by_a_key_pressed_twice() {
    let fake = FakeBackend::seeded();
    arrive(&fake, Kind::Urgent, "Disk full");
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Notifications (1) · Urgent").focus();
    h.run_ok();
    h.key_press(egui::Key::Enter);
    h.run_ok();
    assert_eq!(focused_name(&h), "Notifications");
    h.key_press(egui::Key::Enter);
    h.run_ok();
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    h.key_press(egui::Key::Tab);
    h.run_ok();
    assert_eq!(focused_name(&h), "Dismiss notification 1 from Desk");
}

/// The button that opened the sheet goes with the last message.
#[test]
fn dismissing_the_last_message_by_key_goes_on_from_the_project_shown() {
    let fake = FakeBackend::seeded();
    arrive(&fake, Kind::Info, "Build");
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Notifications (1)").focus();
    h.run_ok();
    h.key_press(egui::Key::Enter);
    h.run_ok();
    h.key_press(egui::Key::Tab);
    h.run_ok();
    h.key_press(egui::Key::Enter);
    h.run_ok();
    fake.update(|s| s.notifications = Default::default());
    h.run_ok();
    let now = focused_name(&h);
    assert!(now.starts_with("garden-planner"), "{now:?}");
}

/// The sheet with `count` messages.
fn opened(fake: &std::sync::Arc<FakeBackend>, count: usize) -> Harness<'static, App> {
    for n in 0..count {
        arrive(fake, Kind::Info, &format!("Message {n}"));
    }
    let mut h = ui_harness(fake.clone());
    h.get_by_label(&format!("Notifications ({count})")).click();
    h.run_ok();
    h
}

/// The level is about every sound: it shows also where notifications are
/// off, and goes only with the sounds themselves.
#[test]
fn what_is_heard_from_another_window_is_a_choice_of_three() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    let click = |h: &mut Harness<'static, App>, name: &str| {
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
    let click = |h: &mut Harness<'static, App>, name: &str| {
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
