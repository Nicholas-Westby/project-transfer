use super::*;
use crate::model::ThemeChoice;

fn me() -> InstanceSettings {
    InstanceSettings {
        id: uuid::Uuid::nil(),
        name: "Studio".into(),
        projects_folder: "/dev".into(),
        conditional_ignores: Vec::new(),
        project_ignores: Default::default(),
        recovery: Default::default(),
        extra_ignores: vec![],
        always_include: vec![],
        removed_default_ignores: vec![],
        last_peer: None,
        theme: ThemeChoice::Dark,
        port: 0,
        last_started: None,
        project_sort: Default::default(),
        project_order: Vec::new(),
        project_groups: Default::default(),
        command_order: Default::default(),
        command_view: Default::default(),
        watch: Default::default(),
        list_width: Default::default(),
        text_size: Default::default(),
        control_api: Default::default(),
        control_transfers: Default::default(),
        remote_timeout: Default::default(),
        proposals: Default::default(),
        proposal_preferences: String::new(),
        sounds: Default::default(),
        away_sounds: Default::default(),
        notifications: Default::default(),
        block_scratchpad: false,
        hide_tours: false,
        unwrapped: false,
        input_types: Vec::new(),
    }
}

#[test]
fn an_unchanged_draft_sends_nothing() {
    assert!(Draft::from(&me()).actions(&me()).is_empty());
}

#[test]
fn only_changed_parts_are_sent() {
    let mut d = Draft::from(&me());
    d.name = "  Desk  ".into();
    d.ignores.list.patterns.push("*.log".into());
    let a = d.actions(&me());
    assert_eq!(a[0], Action::Rename("Desk".into()));
    assert!(matches!(a[1], Action::SetIgnores { .. }));
    assert_eq!(a.len(), 2);
}

#[test]
fn the_types_of_input_are_sent_only_when_the_list_changed() {
    use crate::input_types::{CustomType, InputTypeId};
    let ticket = CustomType {
        id: InputTypeId::from_u128(7),
        name: "Ticket number".into(),
        pattern: "[A-Z]{2}-[0-9]{4}".into(),
        ignore_case: false,
        several_lines: false,
        allow_empty: false,
        valid: vec!["AB-1234".into()],
        invalid: Vec::new(),
    };
    let mut me = me();
    me.input_types = vec![ticket.clone()];
    let mut d = Draft::from(&me);
    assert!(d.actions(&me).is_empty());
    d.types.list.clear();
    assert_eq!(d.actions(&me), [Action::SetInputTypes(Vec::new())]);
}
