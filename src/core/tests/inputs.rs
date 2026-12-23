use super::*;
use crate::command_text::CommandText;

// The command line is unix shell; the runner itself is tested per OS.
#[cfg(unix)]
#[test]
fn a_command_runs_with_the_values_typed_for_its_inputs() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let line = "printf '%s\\n' \"$INPUT_WORDS\"";
    f.act(Action::AddCommand(p.id, CommandText::new("Say", line)));
    let c = f.project().commands[0].clone();
    let hash = Some(crate::commands::command_hash(&c));
    f.act(Action::RunCommand(
        p.id,
        c.id,
        hash.clone(),
        vec![],
        Vec::new(),
    ));
    let refused = f.last_activity();
    assert_eq!(refused.kind, ActivityKind::Error);
    assert!(
        refused.text.contains("needs a value for Words"),
        "{}",
        refused.text
    );
    assert!(f.core.state().command_runs.is_empty());
    let words = "it's \"secret\"";
    let values = vec![("INPUT_WORDS".to_string(), words.to_string())];
    f.act(Action::RunCommand(p.id, c.id, hash, values, Vec::new()));
    wait_until(&f.core, "the command to exit", |s| {
        s.command_runs
            .get(&c.id)
            .is_some_and(|r| r.status == RunStatus::Exited(Some(0)))
    });
    let run = f.core.state().command_runs[&c.id].clone();
    let lines: Vec<&str> = run.lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(lines, [words]);
    // The activity, and so the log, names the input but never its value.
    let activity = f.core.state().activity.clone();
    assert!(activity.iter().any(|l| l.text.contains("for Words")));
    assert!(!activity.iter().any(|l| l.text.contains("secret")));
}

#[test]
fn values_do_not_get_a_changed_command_past_its_confirmation() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let line = "echo \"$INPUT_WORDS\"";
    f.act(Action::AddCommand(p.id, CommandText::new("Say", line)));
    let c = f.project().commands[0].clone();
    let old = crate::commands::command_hash(&c);
    let edited = format!("{line} \"$INPUT_MORE\"");
    f.act(Action::EditCommand(
        p.id,
        c.id,
        CommandText::new("Say", edited),
    ));
    let values = vec![
        ("INPUT_WORDS".to_string(), "a".to_string()),
        ("INPUT_MORE".to_string(), "b".to_string()),
    ];
    f.act(Action::RunCommand(
        p.id,
        c.id,
        Some(old),
        values,
        Vec::new(),
    ));
    let line = f.last_activity();
    assert!(
        line.text.contains("changed after you confirmed it"),
        "{}",
        line.text
    );
    assert!(f.core.state().command_runs.is_empty());
}

fn typed(var: &str, id: &str) -> crate::input_types::TypedInput {
    crate::input_types::TypedInput {
        var: var.into(),
        kind: crate::input_types::InputType::builtin(id),
    }
}

/// Runs `c` with one value and waits for it to print that value.
#[cfg(unix)]
fn prints(f: &Fixture, project: uuid::Uuid, c: &crate::model::Command, value: &str) {
    let hash = Some(crate::commands::command_hash(c));
    let values = vec![(c.input_types[0].var.clone(), value.to_string())];
    f.act(Action::RunCommand(project, c.id, hash, values, Vec::new()));
    wait_until(&f.core, "the command to exit", |s| {
        s.command_runs
            .get(&c.id)
            .is_some_and(|r| r.status == RunStatus::Exited(Some(0)))
    });
    let run = f.core.state().command_runs[&c.id].clone();
    let lines: Vec<&str> = run.lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(lines, [value]);
}

#[cfg(unix)]
#[test]
fn a_value_that_does_not_fit_its_inputs_type_stops_the_run() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let line = "printf '%s\\n' \"$INPUT_COUNT\"";
    let types = vec![typed("INPUT_COUNT", "integer")];
    let text = CommandText::new("Count", line).typed(types.clone());
    f.act(Action::AddCommand(p.id, text));
    let c = f.project().commands[0].clone();
    assert_eq!(c.input_types, types);
    let hash = Some(crate::commands::command_hash(&c));
    for (value, why) in [
        ("12 apples", "must be a whole number, such as 42."),
        ("", "must be a whole number, such as 42. It is empty."),
    ] {
        let values = vec![("INPUT_COUNT".to_string(), value.to_string())];
        f.act(Action::RunCommand(
            p.id,
            c.id,
            hash.clone(),
            values,
            Vec::new(),
        ));
        let refused = f.last_activity();
        assert_eq!(refused.kind, ActivityKind::Error);
        assert_eq!(refused.text, format!("`Count` did not run: Count {why}"));
        assert!(f.core.state().command_runs.is_empty());
    }
    // Nothing that was typed is in the activity, and so in the log.
    let activity = f.core.state().activity.clone();
    assert!(!activity.iter().any(|l| l.text.contains("apples")));
    prints(&f, p.id, &c, "12");
}

#[cfg(unix)]
#[test]
fn a_path_is_followed_in_the_folder_the_command_runs_in() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let folder = f.project().folders[0].local_path.clone().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), folder.join("out")).unwrap();
    let line = "printf '%s\\n' \"$INPUT_FILE\"";
    let text = CommandText::new("Show", line).typed(vec![typed("INPUT_FILE", "path")]);
    f.act(Action::AddCommand(p.id, text));
    let c = f.project().commands[0].clone();
    let hash = Some(crate::commands::command_hash(&c));
    for (value, why) in [
        ("../notes.txt", "It steps out of a folder with \"..\"."),
        (
            "out/notes.txt",
            "It passes through a link that leads out of the folder.",
        ),
    ] {
        let values = vec![("INPUT_FILE".to_string(), value.to_string())];
        f.act(Action::RunCommand(
            p.id,
            c.id,
            hash.clone(),
            values,
            Vec::new(),
        ));
        assert_eq!(
            f.last_activity().text,
            format!(
                "`Show` did not run: File must be a path in the project folder, such as \
                 data/report.csv. {why}"
            )
        );
        assert!(f.core.state().command_runs.is_empty());
    }
    prints(&f, p.id, &c, "data/notes.txt");
}

#[test]
fn an_edit_keeps_the_types_of_the_inputs_it_keeps() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let both = vec![typed("INPUT_DAY", "date"), typed("INPUT_COUNT", "integer")];
    let text = CommandText::new("Report", "report $INPUT_DAY $INPUT_COUNT").typed(both.clone());
    f.act(Action::AddCommand(p.id, text));
    let c = f.project().commands[0].clone();
    assert_eq!(c.input_types, both);
    // The text loses an input; the editor still hands over both types.
    let text = CommandText::new("Report", "report $INPUT_COUNT").typed(both);
    f.act(Action::EditCommand(p.id, c.id, text));
    assert_eq!(
        f.project().commands[0].input_types,
        [typed("INPUT_COUNT", "integer")]
    );
    // Read back from disk as it was saved.
    let stored = f.store().load_projects().unwrap();
    assert_eq!(
        stored[0].commands[0].input_types,
        [typed("INPUT_COUNT", "integer")]
    );
}

#[test]
fn a_required_input_left_blank_stops_the_run() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let mut notes = typed("INPUT_NOTES", "text");
    notes.kind = notes.kind.required();
    let text = CommandText::new("Publish", "echo \"$INPUT_NOTES\"").typed(vec![notes.clone()]);
    f.act(Action::AddCommand(p.id, text));
    let c = f.project().commands[0].clone();
    assert_eq!(c.input_types, [notes.clone()]);
    let hash = Some(crate::commands::command_hash(&c));
    for (value, why) in [
        ("", "must not be left empty."),
        (
            " \n ",
            "must not be left empty. It has nothing to read in it.",
        ),
    ] {
        let values = vec![("INPUT_NOTES".to_string(), value.to_string())];
        f.act(Action::RunCommand(p.id, c.id, hash.clone(), values, vec![]));
        assert_eq!(
            f.last_activity().text,
            format!("`Publish` did not run: Notes {why}")
        );
        assert!(f.core.state().command_runs.is_empty());
    }
    // As it was saved.
    let stored = f.store().load_projects().unwrap();
    assert_eq!(stored[0].commands[0].input_types, [notes]);
}
