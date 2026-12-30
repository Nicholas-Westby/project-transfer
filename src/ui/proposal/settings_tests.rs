use super::*;
use crate::model::{AwaySounds, Sounds, TakeProposals};

fn me() -> InstanceSettings {
    let json = r#"{"id": "00000000-0000-0000-0000-000000000000", "name": "Studio",
        "projects_folder": "/dev", "port": 0}"#;
    serde_json::from_str(json).expect("settings with the rest left out read")
}

#[test]
fn proposals_on_and_sounds_heard_unless_set_otherwise() {
    assert_eq!(
        Choices::of(&me()),
        Choices {
            take: true,
            prefers: String::new(),
            muted: false,
            away: AwaySounds::All,
        }
    );
}

#[test]
fn only_what_changed_is_asked_for() {
    let me = me();
    assert_eq!(Choices::of(&me).actions(&me).count(), 0);
    let off = Choices {
        take: false,
        prefers: " No Python.\r\n".into(),
        muted: true,
        away: AwaySounds::Urgent,
    };
    let asked: Vec<Action> = off.actions(&me).collect();
    assert_eq!(
        asked,
        [
            Action::SetTakeProposals(false),
            Action::SetProposalPreferences("No Python.".into()),
            Action::SetSounds(false),
            Action::SetAwaySounds(AwaySounds::Urgent),
        ]
    );
}

#[test]
fn turning_them_back_asks_for_that() {
    let mut me = me();
    me.proposals = TakeProposals::Off;
    me.sounds = Sounds::Muted;
    let back = Choices {
        take: true,
        prefers: String::new(),
        muted: false,
        away: AwaySounds::All,
    };
    let asked: Vec<Action> = back.actions(&me).collect();
    assert_eq!(
        asked,
        [Action::SetTakeProposals(true), Action::SetSounds(true)]
    );
}
