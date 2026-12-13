use super::*;
use crate::model::InstanceSettings;

const DESK: &str = r#""id":"7d8b6c1e-2f4a-4b5c-9d6e-0f1a2b3c4d5e","name":"Desk",
    "projects_folder":"/work/Dev""#;

/// `instance.json` holding `more` beside what every one holds.
fn read(more: &str) -> InstanceSettings {
    serde_json::from_str(&format!("{{{DESK}{more}}}")).unwrap()
}

#[test]
fn proposals_and_sounds_are_on_unless_turned_off() {
    let old = read("");
    assert_eq!((old.proposals, old.sounds), (TakeProposals::On, Sounds::On));
    assert_eq!(
        old.notifications,
        crate::notifications::Preferences::default()
    );
    let mut off = old;
    off.notifications.enabled = false;
    off.notifications.sound = crate::notifications::Sound::Spoken;
    off.proposals = TakeProposals::Off;
    off.sounds = Sounds::Muted;
    let saved = serde_json::to_string(&off).unwrap();
    let back: InstanceSettings = serde_json::from_str(&saved).unwrap();
    assert_eq!(back, off);
}

/// A value a newer version wrote reads as off for proposals, which lets
/// nothing in unasked, and as the default for sounds.
#[test]
fn a_value_this_version_doesnt_know_reads_forgivingly() {
    let newer = read(r#","proposals":"FromFriendsOnly","sounds":{"volume":3}"#);
    assert_eq!(
        (newer.proposals, newer.sounds),
        (TakeProposals::Off, Sounds::On)
    );
    let future = read(r#","notifications":{"enabled":"Some","sound":"New"}"#);
    assert!(!future.notifications.enabled);
    assert_eq!(
        future.notifications.sound,
        crate::notifications::Sound::Silent
    );
    assert_eq!(read(r#","proposals":null"#).proposals, TakeProposals::Off);
    assert_eq!(read(r#","proposals":"On""#).proposals, TakeProposals::On);
}
