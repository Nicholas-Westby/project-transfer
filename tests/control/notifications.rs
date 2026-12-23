//! Real HTTP and two paired cores with no permission to transfer or run
//! anything. The receiving computer doesn't even have its API turned on.

use crate::api_support::api;
use crate::remote_support::{Pair, another, paired_with_api};
use project_transfer::core::Action;
use project_transfer::notifications::{Kind, Preferences, Sound};
use serde_json::json;

const PATH: &str = "/v1/notify";

/// The sounds the host made since the request to pair, which made one.
fn heard(pair: &Pair) -> usize {
    pair.host.sounds_played() - 1
}

#[test]
fn delivery_identifies_both_ends_and_keeps_the_text_out_of_logs() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    let body = json!({"subject": " Build passed ", "message": "Private details\r\nSecond line"});
    let (status, receipt) = api.post(PATH, body.clone());
    assert_eq!(status, 200, "{receipt}");
    assert_eq!(receipt["delivered"], true);
    assert_eq!(receipt["computer_id"], json!(pair.host_id));
    assert_eq!(receipt["type"], "info");
    assert!(!receipt.to_string().contains("Private details"));
    let first = pair.host.state().notifications[0].clone();
    assert_eq!(receipt["id"], json!(first.id));
    assert_eq!(first.name, pair.sandbox.state().me.name);
    assert_eq!(first.from, pair.sandbox_id);
    assert_eq!(first.note.kind, Kind::Info);
    assert_eq!(first.note.subject, "Build passed");
    assert_eq!(first.note.message, "Private details\nSecond line");
    assert_eq!(heard(&pair), 1);

    let mut next = body;
    next["type"] = json!("urgent");
    next["computer"] = json!(pair.host_id);
    assert_eq!(api.post(PATH, next).0, 200);
    pair.host.act(Action::DismissNotifications(vec![first.id]));
    pair.host.settle();
    {
        let s = pair.host.state();
        assert_eq!(s.notifications.len(), 1);
        assert_eq!(s.notifications[0].note.kind, Kind::Urgent);
    }
    for core in [&pair.host, &pair.sandbox] {
        assert!(
            core.state()
                .activity
                .iter()
                .all(|l| !l.text.contains("Private details") && !l.text.contains("Build passed"))
        );
    }
    assert!(pair.sandbox.state().notifications.is_empty());
    assert_eq!(pair.sandbox.sounds_played(), 0);
    pair.host.act(Action::Unpair(pair.sandbox_id));
    pair.host.settle();
    assert!(pair.host.state().notifications.is_empty());
}

#[test]
fn the_receiver_controls_delivery_and_sound_and_keeps_its_choice() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    let body = json!({"type":"success","subject":"Ready","message":"The preview is ready."});
    let send = || {
        pair.host.settle();
        api.post(PATH, body.clone()).0
    };
    pair.host.act(Action::SetNotifications(Preferences {
        enabled: false,
        sound: Sound::Chimes,
    }));
    assert_eq!(send(), 403);
    assert!(pair.host.state().notifications.is_empty());
    pair.host.act(Action::SetNotifications(Preferences {
        enabled: true,
        sound: Sound::Silent,
    }));
    assert_eq!(send(), 200);
    assert_eq!(heard(&pair), 0);
    let spoken = Preferences {
        enabled: true,
        sound: Sound::Spoken,
    };
    pair.host.act(Action::SetNotifications(spoken));
    assert_eq!(send(), 200);
    assert_eq!(heard(&pair), 1);
    pair.host.act(Action::SetSounds(false));
    pair.host
        .act(Action::PreviewNotification(Sound::Chimes, Kind::Urgent));
    assert_eq!(send(), 200);
    assert_eq!(heard(&pair), 1);
    assert_eq!(pair.host.state().notifications.len(), 3);
    drop(pair);
    let again = crate::core_support::start(dh.path());
    assert!(again.state().notifications.is_empty());
    assert_eq!(again.state().me.notifications, spoken);
}

#[test]
fn only_authenticated_unambiguous_valid_messages_are_sent() {
    let (dh, ds, dt) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    assert_eq!(api.get(PATH, None).0, 401);
    assert_eq!(api.json(PATH).0, 405);
    let missing = api
        .raw("POST /v1/notify HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {token}\r\n\r\n");
    assert!(missing.starts_with("HTTP/1.1 411"), "{missing}");
    for bad in [
        json!({"subject":"No body"}),
        json!({"subject":"  ","message":"Hello"}),
        json!({"subject":"Two\nlines","message":"Hello"}),
        json!({"subject":"Hello","message":"   "}),
        json!({"subject":"Hello","message":"\u{202e}"}),
        json!({"subject":"Hello","message":"abc\0def"}),
        json!({"subject":"Hello","message":"A".repeat(2001)}),
        json!({"subject":"A".repeat(121),"message":"OK"}),
        json!({"subject":"Hello","message":"a\n".repeat(32)}),
        json!({"subject":"Hello","message":"Yes","type":"siren"}),
        json!({"subject":"Hello","message":"Yes","sound":"speak this"}),
        json!({"subject":"Hello","message":"Yes","from":"Desk"}),
    ] {
        assert_eq!(api.post(PATH, bad.clone()).0, 400, "{bad}");
    }
    let third = another(&pair.sandbox, dt.path());
    let mut note = json!({"subject":"Done","message":"Great"});
    assert_eq!(api.post(PATH, note.clone()).0, 400);
    note["computer"] = json!("Not a computer");
    assert_eq!(api.post(PATH, note.clone()).0, 404);
    assert!(pair.host.state().notifications.is_empty());
    assert_eq!(heard(&pair), 0);
    note["computer"] = json!(third.state().me.id);
    assert_eq!(api.post(PATH, note).0, 200);
    assert_eq!(third.state().notifications.len(), 1);
    assert!(pair.host.state().notifications.is_empty());
}

#[test]
fn a_burst_returns_retry_after_without_showing_or_playing_the_excess() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired_with_api(dh.path(), ds.path());
    let api = api(&pair.sandbox);
    let body = json!({"subject": "Done", "message":"Ready"});
    for _ in 0..10 {
        assert_eq!(api.post(PATH, body.clone()).0, 200);
    }
    let text = body.to_string();
    let answer = api.raw(&format!(
        "POST /v1/notify HTTP/1.1\r\nHost: {{host}}\r\nAuthorization: Bearer {{token}}\r\nContent-Length: {}\r\n\r\n{text}", text.len()));
    assert!(answer.starts_with("HTTP/1.1 429"), "{answer}");
    assert!(answer.to_lowercase().contains("retry-after:"), "{answer}");
    assert!(answer.contains("retry_after_seconds"), "{answer}");
    assert_eq!(pair.host.state().notifications.len(), 10);
    assert_eq!(heard(&pair), 10);
}
