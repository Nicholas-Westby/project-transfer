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
    assert!(CommandText::new("Build", "make").savable(None));
    let nameless = CommandText::new(" ", "make").described("Builds it.");
    assert!(!nameless.savable(None));
    assert!(!CommandText::new("Build", "\n").savable(None));
}

/// Transfers and offers bring other computers the start of a longer name
/// only, and a proposal can't name a command by all of it.
#[test]
fn a_name_has_at_most_100_characters_unless_it_was_longer_and_stays() {
    let long = |n| "é".repeat(n);
    let too_long = Some("The name is over 100 characters. Give it a shorter one.".to_string());
    assert_eq!(name_problem(&long(100), None), None);
    assert_eq!(name_problem(&format!(" {} ", long(100)), None), None);
    assert_eq!(name_problem(&long(101), None), too_long);
    let was = long(120);
    assert_eq!(name_problem(&was, Some(&was)), None);
    assert_eq!(name_problem(&format!("{was} "), Some(&was)), None);
    assert_eq!(name_problem(&long(119), Some(&was)), too_long);
    assert_eq!(name_problem(&long(121), Some(&was)), too_long);
    let text = |n| CommandText::new(long(n), "make");
    assert!(text(100).savable(None) && !text(101).savable(None));
    assert!(text(120).savable(Some(&was)) && !text(119).savable(Some(&was)));
}

#[test]
fn commands_saved_or_sent_before_descriptions_read_as_undescribed() {
    let old = r#"{"id":"00000000-0000-0000-0000-000000000001","label":"Build",
        "line":"make","created_on":"MacOs","updated_at_ms":5,"deleted":false}"#;
    let c: Command = serde_json::from_str(old).unwrap();
    assert_eq!(c.minimum_s, None);
    let s: SharedCommand = serde_json::from_str(old).unwrap();
    assert_eq!(
        (c.description, s.description),
        (String::new(), String::new())
    );
}

#[test]
fn only_declared_configuration_survives_edits_and_debug_omits_values() {
    let mut t = CommandText::new(
        "Tag",
        "$CONFIG_A ${CONFIG_A} $env:CONFIG_B ${env:CONFIG_C} $INPUT_X",
    );
    for var in ["PATH", "CONFIG_A", "INPUT_X", "CONFIG_OLD"] {
        t.local.values.insert(var.into(), "private value".into());
    }
    let t = t.tidied();
    assert_eq!(t.local.values.len(), 3);
    assert_eq!(t.local.values["CONFIG_A"], "private value");
    assert_eq!(t.local.values["CONFIG_B"], "");
    assert_eq!(t.local.values["CONFIG_C"], "");
    assert!(!format!("{t:?}").contains("private value"));
}

#[test]
fn a_variable_with_no_saved_value_keeps_nothing_here_and_hides_no_inherited_one() {
    use crate::remote_commands::{configure, kept_here};
    let saved = r#"{"id":"00000000-0000-0000-0000-000000000001","label":"Deploy",
        "line":"deploy \"$CONFIG_SERVER\" \"$CONFIG_HOME\"","created_on":"MacOs",
        "updated_at_ms":5,"deleted":false}"#;
    let mut c: Command = serde_json::from_str(saved).unwrap();
    let pair = |var: &str, value: &str| (var.to_string(), value.to_string());
    let inherited = |var: &str| var == "CONFIG_HOME";

    // Naming a variable saves nothing, so the command still travels, and
    // what this app's environment gives it stays as it is.
    let named = c.text().tidied().local;
    assert_eq!(named.values.len(), 2);
    assert!(named.empty());
    configure(&mut c, named);
    assert!(!kept_here(&c));
    assert_eq!(
        c.environment_over(vec![], inherited),
        [pair("CONFIG_SERVER", "")]
    );

    let mut set = c.text().tidied().local;
    set.values.insert("CONFIG_HOME".into(), "/srv".into());
    assert!(!set.empty());
    configure(&mut c, set);
    assert!(kept_here(&c));
    assert_eq!(
        c.environment_over(vec![pair("INPUT_X", "1")], inherited),
        [
            pair("INPUT_X", "1"),
            pair("CONFIG_HOME", "/srv"),
            pair("CONFIG_SERVER", "")
        ]
    );
}
