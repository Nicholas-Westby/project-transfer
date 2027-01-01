use super::*;
use crate::input_types::{CustomType, InputType, TypedInput};
use crate::proposals::{Item, NewCommand, Received, State};
use uuid::Uuid;

/// `item`, alone in a proposal, as it shows with the types `custom`.
fn shown(item: &Item, custom: &[CustomType]) -> Option<Shown> {
    let proposal = Received {
        id: Uuid::from_u128(5),
        from: Uuid::from_u128(2),
        from_name: "Laptop".into(),
        at_ms: 0,
        items: vec![item.clone()],
        reply: String::new(),
        done_at_ms: None,
    };
    super::shown(&proposal, 0, &[], custom)
}

fn tag(name: &str, pattern: &str) -> CustomType {
    CustomType {
        id: Uuid::from_u128(7),
        name: name.into(),
        pattern: pattern.into(),
        ignore_case: false,
        several_lines: false,
        allow_empty: false,
        valid: Vec::new(),
        invalid: Vec::new(),
    }
}

/// `Tag`, its input of the type as it was when the proposal came.
fn tagging(then: CustomType) -> Item {
    Item {
        options: Default::default(),
        project: Uuid::from_u128(1),
        note: String::new(),
        reason: String::new(),
        what: What::New(NewCommand {
            label: "Tag".into(),
            line: "git tag \"$INPUT_TAG\"".into(),
            description: String::new(),
            types: vec![TypedInput {
                var: "INPUT_TAG".into(),
                kind: InputType::Custom(then),
            }],
        }),
        rejection_reason: String::new(),
        state: State::Waiting,
        problem: None,
    }
}

fn pattern(s: &Shown) -> (String, String) {
    match &s.after.types[0].kind {
        InputType::Custom(c) => (c.name.clone(), c.pattern.clone()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_type_this_computers_user_made_shows_as_their_settings_have_it_now() {
    let item = tagging(tag("Release tag", r"v\d+"));
    let now = [tag("Version tag", r"v\d+\.\d+")];
    let s = shown(&item, &now).unwrap();
    assert_eq!(
        pattern(&s),
        ("Version tag".to_string(), r"v\d+\.\d+".to_string())
    );
    assert_eq!(s.unacceptable(), None);
    // What is shown is what the hash covers: it changes with the type.
    let then = shown(&item, &[tag("Release tag", r"v\d+")]).unwrap();
    assert_ne!(s.hash, then.hash);
}

#[test]
fn a_type_gone_from_settings_leaves_the_item_unacceptable() {
    let item = tagging(tag("Release tag", r"v\d+"));
    let s = shown(&item, &[]).unwrap();
    assert_eq!(s.gone, ["Release tag"]);
    let why = s.unacceptable().unwrap();
    assert!(
        why.starts_with("The input type `Release tag` is gone from Settings on this computer"),
        "{why}"
    );
    assert!(why.ends_with("Reject it."), "{why}");
}
