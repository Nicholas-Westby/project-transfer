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

#[test]
fn the_commands_show_in_full_unless_the_compact_view_is_chosen() {
    assert_eq!(read("").command_view, CommandView::Full);
    let mut compact = read("");
    compact.command_view = CommandView::Compact;
    let saved = serde_json::to_string(&compact).unwrap();
    let back: InstanceSettings = serde_json::from_str(&saved).unwrap();
    assert_eq!(back, compact);
    for unknown in [r#""Tiles""#, "null", r#"{"columns":2}"#] {
        let newer = read(&format!(r#","command_view":{unknown}"#));
        assert_eq!(newer.command_view, CommandView::Full, "{unknown}");
    }
}

#[test]
fn the_tours_show_until_they_are_hidden() {
    assert!(!read("").hide_tours);
    let mut me = read("");
    me.hide_tours = true;
    let saved = serde_json::to_string(&me).unwrap();
    let back: InstanceSettings = serde_json::from_str(&saved).unwrap();
    assert!(back.hide_tours);
    for unknown in [r#""Some""#, "null", "1"] {
        let newer = read(&format!(r#","hide_tours":{unknown}"#));
        assert!(!newer.hide_tours, "{unknown}");
    }
}

/// Settings from before there was a level make every sound, and a level a
/// newer version added makes none: it was chosen to hear less.
#[test]
fn sounds_play_in_the_background_unless_a_level_says_otherwise() {
    assert_eq!(read("").away_sounds, AwaySounds::All);
    for level in [AwaySounds::All, AwaySounds::Urgent, AwaySounds::Never] {
        let mut me = read("");
        me.away_sounds = level;
        let saved = serde_json::to_string(&me).unwrap();
        let back: InstanceSettings = serde_json::from_str(&saved).unwrap();
        assert_eq!(back.away_sounds, level);
    }
    for unknown in [r#""Workdays""#, "null", r#"{"quiet":2}"#] {
        let newer = read(&format!(r#","away_sounds":{unknown}"#));
        assert_eq!(newer.away_sounds, AwaySounds::Never, "{unknown}");
    }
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
