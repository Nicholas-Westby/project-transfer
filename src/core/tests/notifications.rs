use super::*;
use crate::notifications::{Delivery, Kind, Notification, Preferences, Sound};
use crate::protocol::Response;
use crate::sound::{Speaker, chime, testing::held};

#[test]
fn raw_requests_still_need_a_paired_peer_and_valid_text() {
    let f = Fixture::new();
    let sender = Fixture::new();
    let id = paired::id(&sender);
    let fingerprint = sender.core.core.shared.identity.fingerprint();
    let submit = |message: &str| {
        let note = Notification {
            kind: Kind::Urgent,
            subject: "Notice".into(),
            message: message.into(),
        };
        f.core
            .runtime
            .as_ref()
            .unwrap()
            .block_on(f.core.core.receive_notification(id, &fingerprint, note))
    };
    assert!(matches!(submit("Ready"), Response::Refused { .. }));
    paired::pair(&f, &sender, None, None);
    {
        let mut p = f.core.core.shared.peers.blocking_write();
        p[0].fingerprint = "changed".into();
    }
    assert!(matches!(submit("Ready"), Response::Refused { .. }));
    paired::pair(&f, &sender, None, None);
    assert!(matches!(
        submit("Bad\u{202e}text"),
        Response::Notification(Delivery::Invalid(_))
    ));
    assert!(f.core.state().notifications.is_empty());
    assert_eq!(f.core.sounds_played(), 0);
    assert!(matches!(
        submit("Ready"),
        Response::Notification(Delivery::Received(_))
    ));
    assert_eq!(f.core.sounds_played(), 1);
    assert_eq!(f.core.state().notifications[0].from, id);
}

#[test]
fn attention_is_informational_and_only_when_the_window_is_in_the_background() {
    let f = Fixture::new();
    let ctx = egui::Context::default();
    let state = StateHandle::new(f.core.state().clone(), Some(ctx.clone()));
    for focused in [true, false] {
        let input = egui::RawInput {
            focused,
            ..Default::default()
        };
        ctx.run_ui(input.clone(), |_| {}).textures_delta.clear();
        // The network event happens between frames.
        state.attention_if_away();
        let mut out = ctx.run_ui(input, |_| {});
        out.textures_delta.clear();
        let commands = out.viewport_output.values().flat_map(|v| &v.commands);
        let count = commands
            .filter(|c| {
                matches!(
                    c,
                    egui::ViewportCommand::RequestUserAttention(
                        egui::UserAttentionType::Informational
                    )
                )
            })
            .count();
        assert_eq!(count, usize::from(!focused));
    }
}

/// Once minimized it draws no frame that would say it lost the keyboard.
#[test]
fn a_window_minimized_from_the_front_is_in_the_background_at_once() {
    let f = Fixture::new();
    let ctx = egui::Context::default();
    let state = StateHandle::new(f.core.state().clone(), Some(ctx.clone()));
    let mut input = egui::RawInput {
        focused: true,
        ..Default::default()
    };
    ctx.run_ui(input.clone(), |_| {}).textures_delta.clear();
    input.focused = false;
    let window = input.viewports.entry(egui::ViewportId::ROOT).or_default();
    window.minimized = Some(true);
    let _ = ctx.run_logic(&input, |_| {});
    state.attention_if_away();
    let asked = ctx.run_logic(&input, |_| {}).viewport_commands;
    assert_eq!(asked.values().flatten().count(), 1);
}

/// A sound can wait seconds for its turn: one heard after its user muted
/// them would say the choice hadn't taken.
#[test]
fn a_choice_of_quiet_drops_the_sounds_still_waiting() {
    let f = Fixture::new();
    let runtime = f.core.runtime.as_ref().unwrap();
    let notifications = |enabled, sound| {
        let prefs = Preferences { enabled, sound };
        Action::SetNotifications(prefs)
    };
    for (choice, chimes) in [
        (Action::SetSounds(false), false),
        (notifications(true, Sound::Silent), true),
        (notifications(false, Sound::Chimes), true),
    ] {
        let (play, p) = held();
        let mut core = f.core.core.clone();
        core.speaker = std::sync::Arc::new(Speaker::through(play));
        core.speaker.notification(Sound::Chimes, Kind::Info);
        p.next();
        core.speaker.notification(Sound::Chimes, Kind::Urgent);
        core.speaker.chime();
        runtime.block_on(core.handle(choice)).unwrap();
        if chimes {
            p.end();
            assert_eq!(p.next(), chime::wav(), "the proposal's is no notification");
        }
        p.end_last();
    }
}
