use super::{FakeBackend, shot};
use egui_kittest::kittest::Queryable;
use project_transfer::notifications::{Kind, Notification, Received};
use std::path::Path;

pub fn all(dir: &Path) {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let p = &s.peers[0].peer;
        let now = project_transfer::transfer::projects::now_ms();
        let note = |kind, subject: &str, message: &str, ago: i64| Received {
            id: uuid::Uuid::from_u128(ago as u128),
            name: p.name.clone(),
            from: p.id,
            at_ms: now - ago * 1000,
            note: Notification {
                kind,
                subject: subject.into(),
                message: message.into(),
            },
        };
        s.activity.clear();
        s.notifications = vec![
            note(
                Kind::Urgent,
                "Release needs a decision",
                "The staging checks found two changes. Review the preview before publishing.",
                14,
            ),
            note(
                Kind::Success,
                "Build passed",
                "All 83 tests passed. The preview is ready.",
                220,
            ),
            note(
                Kind::Info,
                "New images available",
                "The spring catalog has 12 new images in the shared folder.",
                725,
            ),
        ]
        .into();
    });
    shot(dir, "52-notification", fake.clone(), |_| {});
    shot(dir, "52-notifications-inbox", fake, |h| {
        h.get_by_label("Notifications (3) · Urgent")
            .click_accesskit();
    });
    shot(
        dir,
        "52-notifications-settings",
        FakeBackend::seeded(),
        |h| {
            h.get_by_label("Settings").click_accesskit();
            h.run_ok();
            super::fixed_address(h);
            h.get_by_label("Spoken labels").scroll_to_me();
            h.run_ok();
            h.get_by_label("Spoken labels").click_accesskit();
        },
    );
}
