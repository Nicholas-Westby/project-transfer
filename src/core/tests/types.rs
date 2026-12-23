use super::*;
use crate::command_text::CommandText;
use crate::input_types::{CustomType, InputType, InputTypeId, TypedInput};

fn ticket() -> CustomType {
    CustomType {
        id: InputTypeId::from_u128(900),
        name: "Ticket number".into(),
        pattern: r"[A-Z]{2}-\d{4}".into(),
        ignore_case: false,
        several_lines: false,
        allow_empty: false,
        valid: vec!["AB-1234".into()],
        invalid: vec!["ab-1234".into()],
    }
}

fn uses(t: &CustomType) -> Vec<TypedInput> {
    vec![TypedInput {
        var: "INPUT_TICKET".into(),
        kind: InputType::Custom(t.clone()),
    }]
}

const LINE: &str = "close \"$INPUT_TICKET\"";

#[test]
fn types_made_in_settings_are_saved_tidied() {
    let f = Fixture::new();
    let typed = CustomType {
        name: "  Ticket number ".into(),
        valid: vec![" AB-1234 ".into(), String::new()],
        ..ticket()
    };
    f.act(Action::SetInputTypes(vec![typed]));
    assert_eq!(f.core.state().me.input_types, [ticket()]);
    assert_eq!(f.last_activity().text, "Saved the input types.");
    let stored = f.store().load_or_create_instance().unwrap();
    assert_eq!(stored.input_types, [ticket()]);
    // Saving the same again says nothing.
    let before = f.core.state().activity.len();
    f.act(Action::SetInputTypes(vec![ticket()]));
    assert_eq!(f.core.state().activity.len(), before);
}

#[test]
fn a_type_with_something_to_fix_is_not_saved_and_says_what() {
    let f = Fixture::new();
    f.act(Action::SetInputTypes(vec![ticket()]));
    let broken = CustomType {
        pattern: "[A-Z".into(),
        ..ticket()
    };
    f.act(Action::SetInputTypes(vec![broken]));
    let said = f.last_activity();
    assert_eq!(said.kind, ActivityKind::Error);
    assert_eq!(
        said.text,
        "The input types were not saved. “Ticket number”: The pattern can't be read: unclosed \
         character class."
    );
    assert_eq!(f.core.state().me.input_types, [ticket()]);

    let twin = CustomType {
        id: InputTypeId::from_u128(901),
        ..ticket()
    };
    f.act(Action::SetInputTypes(vec![ticket(), twin]));
    assert!(
        f.last_activity()
            .text
            .ends_with("Another type is called “Ticket number”. Choose a different name."),
        "{}",
        f.last_activity().text
    );
    assert_eq!(f.core.state().me.input_types, [ticket()]);
}

#[test]
fn a_type_saved_before_the_app_had_one_of_that_name_holds_no_other_up() {
    let own = CustomType {
        id: InputTypeId::from_u128(902),
        name: "IP address".into(),
        pattern: r"10\.0\.0\.\d+".into(),
        valid: vec!["10.0.0.5".into()],
        invalid: vec![],
        ..ticket()
    };
    let dir = tempfile::tempdir().unwrap();
    let store = store_in(dir.path());
    let mut me = store.load_or_create_instance().unwrap();
    me.input_types = vec![own.clone()];
    store.save_instance(&me).unwrap();
    drop(store);
    let core = AppCore::start_with(store_in(dir.path()), None, opts(dir.path())).unwrap();
    let f = Fixture { dir, core };

    f.act(Action::SetInputTypes(vec![own.clone(), ticket()]));
    assert_eq!(f.last_activity().text, "Saved the input types.");
    assert_eq!(f.core.state().me.input_types, [own.clone(), ticket()]);

    // Once it changes, it is held to the rules as any other type is.
    let changed = CustomType {
        ignore_case: true,
        ..own.clone()
    };
    f.act(Action::SetInputTypes(vec![changed, ticket()]));
    assert_eq!(
        f.last_activity().text,
        "The input types were not saved. “IP address”: “IP address” is one of the app's own \
         types. Choose a different name."
    );
    assert_eq!(f.core.state().me.input_types, [own, ticket()]);
}

#[test]
fn changing_a_type_changes_it_in_every_command_that_uses_it() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    f.act(Action::SetInputTypes(vec![ticket()]));
    let text = CommandText::new("Close", LINE).typed(uses(&ticket()));
    f.act(Action::AddCommand(p.id, text.clone()));
    f.act(Action::AddSharedCommand(
        p.id,
        CommandText::new("Reopen", "reopen \"$INPUT_TICKET\"").typed(uses(&ticket())),
    ));
    f.act(Action::AddCommand(p.id, CommandText::new("Build", "make")));
    let before = f.project().commands.clone();

    let longer = CustomType {
        pattern: r"[A-Z]{2,3}-\d{4}".into(),
        valid: vec!["AB-1234".into(), "ABC-1234".into()],
        ..ticket()
    };
    f.act(Action::SetInputTypes(vec![longer.clone()]));
    assert_eq!(
        f.last_activity().text,
        "Saved the input types. 2 commands that use them now hold their values to the new \
         ones."
    );
    let after = f.project().commands.clone();
    for (old, new) in before.iter().zip(&after) {
        if old.label == "Build" {
            assert_eq!(
                old, new,
                "a command that doesn't use the type is left alone"
            );
            continue;
        }
        assert_eq!(new.input_types, uses(&longer), "{}", new.label);
        // Stamped as an edit, so the change travels as any other does.
        assert!(new.updated_at_ms > old.updated_at_ms, "{}", new.label);
    }
    // The shared command itself follows, and so its linked command agrees.
    let library = f.core.state().shared_commands.clone();
    assert_eq!(library[0].input_types, uses(&longer));
    let linked = after.iter().find(|c| c.label == "Reopen").unwrap();
    assert_eq!(linked.updated_at_ms, library[0].updated_at_ms);
}

#[test]
fn a_command_keeps_checking_against_a_type_that_was_removed_from_settings() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    f.act(Action::SetInputTypes(vec![ticket()]));
    let text = CommandText::new("Close", LINE).typed(uses(&ticket()));
    f.act(Action::AddCommand(p.id, text));
    f.act(Action::SetInputTypes(Vec::new()));
    assert!(f.core.state().me.input_types.is_empty());
    assert_eq!(f.project().commands[0].input_types, uses(&ticket()));
    let c = f.project().commands[0].clone();
    let hash = Some(crate::commands::command_hash(&c));
    let values = vec![("INPUT_TICKET".to_string(), "nope".to_string())];
    f.act(Action::RunCommand(p.id, c.id, hash, values, Vec::new()));
    assert_eq!(
        f.last_activity().text,
        "`Close` did not run: Ticket must fit the type “Ticket number”, such as AB-1234."
    );
}

#[test]
fn an_input_that_must_have_an_answer_still_must_once_its_type_changed() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let loose = CustomType {
        allow_empty: true,
        ..ticket()
    };
    let required = |t: &CustomType| {
        vec![TypedInput {
            var: "INPUT_TICKET".into(),
            kind: InputType::Custom(t.clone()).required(),
        }]
    };
    f.act(Action::SetInputTypes(vec![loose.clone()]));
    let text = CommandText::new("Close", LINE).typed(required(&loose));
    f.act(Action::AddCommand(p.id, text));
    assert_eq!(f.project().commands[0].input_types, required(&loose));
    // For a while the type takes no empty value by itself, which nobody
    // meant as a word on this input.
    for t in [ticket(), loose.clone()] {
        f.act(Action::SetInputTypes(vec![t.clone()]));
        let kind = f.project().commands[0].input_types[0].kind.clone();
        assert_eq!(kind.base(), &InputType::Custom(t));
        assert_eq!(kind.needs_answer(), Some(true));
    }
    assert_eq!(f.project().commands[0].input_types, required(&loose));
}
