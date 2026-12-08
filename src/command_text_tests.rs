use super::*;

#[test]
fn a_pasted_script_keeps_its_lines_without_windows_line_ends() {
    let t = CommandText::new(" Build ", "\r\nnpm install\r\nnpm run build\r\n").tidied();
    assert_eq!(t.label, "Build");
    assert_eq!(t.line, "npm install\nnpm run build");
}

#[test]
fn a_description_is_trimmed_and_kept_to_its_length() {
    let t = CommandText::new("Build", "make").described("  Builds it.\n");
    assert_eq!(t.tidied().description, "Builds it.");
    let long = "é".repeat(MAX_COMMAND_DESCRIPTION_CHARS + 20);
    let kept = CommandText::new("Build", "make").described(long).tidied();
    assert_eq!(
        kept.description.chars().count(),
        MAX_COMMAND_DESCRIPTION_CHARS
    );
}

#[test]
fn a_command_needs_a_label_and_a_line_but_not_a_description() {
    assert!(CommandText::new("Build", "make").filled());
    assert!(
        !CommandText::new(" ", "make")
            .described("Builds it.")
            .filled()
    );
    assert!(!CommandText::new("Build", "\n").filled());
}

#[test]
fn commands_saved_or_sent_before_descriptions_read_as_undescribed() {
    let old = r#"{"id":"00000000-0000-0000-0000-000000000001","label":"Build",
        "line":"make","created_on":"MacOs","updated_at_ms":5,"deleted":false}"#;
    let c: Command = serde_json::from_str(old).unwrap();
    let s: SharedCommand = serde_json::from_str(old).unwrap();
    assert_eq!(
        (c.description, s.description),
        (String::new(), String::new())
    );
}
