use super::super::testing::{chain, command, group, step};
use super::*;
use crate::input_types::TypedInput;
use crate::model::Command;

/// A release whose two tags go to two steps, one of which takes a file.
fn release() -> Chain<Command> {
    let tag = command(1, "Tag", "git tag \"$INPUT_TAG\"");
    let mut notes = command(
        2,
        "Notes",
        "gh release create \"$INPUT_TAG\" -F \"$INPUT_NOTES\"",
    );
    notes.input_types = vec![TypedInput {
        var: "INPUT_NOTES".into(),
        kind: InputType::builtin("file"),
    }];
    chain([step(tag), group("Publish", [step(notes)])])
}

#[test]
fn an_input_goes_by_its_step_and_its_name() {
    let shown = release().shown();
    let keys: Vec<(String, String)> = shown
        .inputs()
        .iter()
        .map(|i| (i.key(), i.command.label.clone()))
        .collect();
    let want = [
        ("1.INPUT_TAG", "Tag"),
        ("2.1.INPUT_TAG", "Notes"),
        ("2.1.INPUT_NOTES", "Notes"),
    ];
    let want: Vec<_> = want.map(|(k, c)| (k.to_string(), c.to_string())).into();
    assert_eq!(keys, want);
    // The place names the folder of its files, which no other input of the
    // run may share.
    let files = shown.file_inputs();
    assert_eq!(files.len(), 1);
    assert_eq!(
        (files[0].var.as_str(), files[0].place),
        ("2.1.INPUT_NOTES", 3)
    );
    assert_eq!(files[0].takes, crate::input_types::Files::One);
}

#[test]
fn what_is_sent_for_a_run_reaches_the_steps_it_was_given_for() {
    let given = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        let pairs = pairs.iter();
        pairs.map(|(k, v)| (k.to_string(), v.to_string())).collect()
    };
    let notes = vec![PathBuf::from("/home/me/notes.md")];
    let args = vec![
        Args {
            values: given(&[("INPUT_TAG", "v1")]),
            files: Vec::new(),
        },
        Args {
            values: given(&[("INPUT_TAG", "v2")]),
            files: vec![("INPUT_NOTES".into(), notes.clone())],
        },
    ];
    let (values, files) = release().sent(args.clone());
    assert_eq!(
        values,
        given(&[("1.INPUT_TAG", "v1"), ("2.1.INPUT_TAG", "v2")])
    );
    assert_eq!(files, [("2.1.INPUT_NOTES".to_string(), notes)]);
    let back = release().args(&values, None);
    assert_eq!(back[0], args[0]);
    assert_eq!(back[1].values, args[1].values);
    // What names no step of it reaches none.
    let strays = given(&[
        ("INPUT_TAG", "x"),
        ("2.INPUT_TAG", "x"),
        ("3.INPUT_TAG", "x"),
    ]);
    assert_eq!(
        release().args(&strays, None),
        [Args::default(), Args::default()]
    );
}
