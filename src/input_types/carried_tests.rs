//! A command's types go wherever its text goes, and nowhere its text
//! doesn't.

use super::*;
use crate::command_text::CommandText;
use crate::model::{Command, Folder, Os, Project, SharedCommand};
use crate::remote_commands::{allow, as_sent, deleted_here, from_peer, offered};
use crate::shared_commands::{merge_shared, reconcile};
use uuid::Uuid;

const LINE: &str = "report --from $INPUT_DAY --count $INPUT_COUNT";

fn typed(var: &str, id: &str) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    }
}

fn types() -> Vec<TypedInput> {
    vec![typed("INPUT_DAY", "date"), typed("INPUT_COUNT", "integer")]
}

fn command(linked_to: Option<Uuid>, at: i64) -> Command {
    Command {
        id: Uuid::new_v4(),
        label: "Report".into(),
        line: LINE.into(),
        description: String::new(),
        input_types: types(),
        created_on: Os::MacOs,
        updated_at_ms: at,
        deleted: false,
        chain: None,
        confirm: false,
        minimum_s: None,
        last_run_hash: None,
        linked_to,
        remote: None,
    }
}

fn project(commands: Vec<Command>) -> Project {
    let folder = Folder {
        id: Uuid::new_v4(),
        name: "app".into(),
        local_path: None,
    };
    Project {
        id: Uuid::new_v4(),
        name: "garden".into(),
        primary: folder.id,
        folders: vec![folder],
        commands,
        last_transfer: None,
        description: Default::default(),
    }
}

#[test]
fn saving_keeps_a_type_only_for_an_input_the_text_still_has() {
    let text = CommandText::new("Report", LINE).typed(vec![
        typed("INPUT_COUNT", "integer"),
        typed("INPUT_GONE", "date"),
        typed("INPUT_DAY", "text"),
    ]);
    assert_eq!(text.tidied().types, [typed("INPUT_COUNT", "integer")]);
    // Renaming an input in the text leaves its old type behind.
    let renamed = CommandText {
        line: "report --count $INPUT_HOW_MANY".into(),
        ..text
    };
    assert!(renamed.tidied().types.is_empty());
}

#[test]
fn a_commands_text_comes_with_its_types() {
    let c = command(None, 5);
    assert_eq!(c.text().types, types());
    let s = SharedCommand {
        local: None,
        id: Uuid::new_v4(),
        label: c.label.clone(),
        line: c.line.clone(),
        description: String::new(),
        input_types: types(),
        created_on: Os::MacOs,
        updated_at_ms: 5,
        deleted: false,
    };
    assert_eq!(s.text().types, types());
}

#[test]
fn commands_saved_or_sent_before_types_read_as_untyped_and_are_written_the_same() {
    let old = r#"{"id":"00000000-0000-0000-0000-000000000001","label":"Build","line":"make","description":"","created_on":"MacOs","updated_at_ms":5,"deleted":false}"#;
    let s: SharedCommand = serde_json::from_str(old).unwrap();
    assert!(s.input_types.is_empty());
    // Untyped commands stay as an older version wrote them.
    assert_eq!(serde_json::to_string(&s).unwrap(), old);
    let c: Command = serde_json::from_str(old).unwrap();
    assert!(c.input_types.is_empty());
    assert!(!serde_json::to_string(&c).unwrap().contains("input_types"));
}

#[test]
fn a_linked_command_takes_its_shared_commands_types_and_gives_its_own() {
    // A shared command this computer lacks comes in with a linked command.
    let shared_id = Uuid::new_v4();
    let mut projects = vec![project(vec![command(Some(shared_id), 5)])];
    let mut library = Vec::new();
    assert!(reconcile(&mut projects, &mut library));
    assert_eq!(library[0].input_types, types());

    // A newer shared version retypes every command linked to it.
    library[0].input_types = vec![typed("INPUT_COUNT", "number")];
    library[0].updated_at_ms = 9;
    assert!(reconcile(&mut projects, &mut library));
    assert_eq!(
        projects[0].commands[0].input_types,
        [typed("INPUT_COUNT", "number")]
    );
    assert!(!reconcile(&mut projects, &mut library));

    // Cutting the link on a deletion keeps the types the deletion had.
    library[0].deleted = true;
    library[0].updated_at_ms = 12;
    library[0].input_types = vec![typed("INPUT_DAY", "date")];
    assert!(reconcile(&mut projects, &mut library));
    let c = &projects[0].commands[0];
    assert_eq!(c.linked_to, None);
    assert_eq!(c.input_types, [typed("INPUT_DAY", "date")]);
}

#[test]
fn a_linked_command_gives_back_the_types_an_older_version_dropped_from_the_shared_one() {
    // The shared command came by way of a computer that drops types; the
    // linked command came from one that keeps them. Same edit, same stamp.
    let shared_id = Uuid::new_v4();
    let c = command(Some(shared_id), 5);
    let mut library = vec![SharedCommand {
        local: None,
        id: shared_id,
        label: c.label.clone(),
        line: c.line.clone(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::MacOs,
        updated_at_ms: 5,
        deleted: false,
    }];
    let mut projects = vec![project(vec![c])];
    assert!(reconcile(&mut projects, &mut library));
    assert_eq!(library[0].input_types, types());
    assert_eq!(projects[0].commands[0].input_types, types());
    assert!(!reconcile(&mut projects, &mut library));
}

#[test]
fn shared_commands_settle_on_the_types_an_older_version_dropped() {
    let c = command(None, 5);
    let full = SharedCommand {
        local: None,
        id: Uuid::nil(),
        label: c.label,
        line: c.line,
        description: String::new(),
        input_types: types(),
        created_on: Os::MacOs,
        updated_at_ms: 5,
        deleted: false,
    };
    let dropped = SharedCommand {
        local: None,
        input_types: Vec::new(),
        ..full.clone()
    };
    for (mine, theirs) in [(&dropped, &full), (&full, &dropped)] {
        let m = merge_shared(std::slice::from_ref(mine), std::slice::from_ref(theirs));
        assert_eq!(m[0].input_types, types());
    }
}

#[test]
fn a_paired_computer_is_told_the_types_of_what_it_may_run() {
    let sandbox = Uuid::from_u128(7);
    let mut c = command(None, 5);
    allow(&mut c, &[sandbox], 20);
    let all = vec![project(vec![c])];
    assert_eq!(offered(&all, sandbox)[0].input_types, types());
}

#[test]
fn a_kept_commands_types_stay_here_with_its_text() {
    let ticket = CustomType {
        id: InputTypeId::new_v4(),
        name: "Ticket number".into(),
        pattern: "[A-Z]{2}-[0-9]{4}".into(),
        ignore_case: false,
        several_lines: false,
        allow_empty: false,
        valid: vec!["AB-1234".into()],
        invalid: Vec::new(),
    };
    let mut c = command(None, 5);
    c.input_types[0].kind = InputType::Custom(ticket);
    // A command that travels takes its types along, a custom one whole.
    assert_eq!(as_sent(&c).input_types, c.input_types);
    assert_eq!(from_peer(&c).input_types, c.input_types);
    allow(&mut c, &[Uuid::from_u128(7)], 20);
    assert!(as_sent(&c).input_types.is_empty());
    deleted_here(&mut c);
    assert!(c.input_types.is_empty());
}
