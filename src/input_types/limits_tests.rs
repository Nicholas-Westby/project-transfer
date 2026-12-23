use super::*;
use crate::command_inputs::inputs;
use crate::input_types::asking_problem;

fn typed(var: &str, id: &str) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    }
}

/// A command with `count` inputs, each a whole number.
fn numbers(count: usize) -> (String, Vec<TypedInput>) {
    let vars: Vec<String> = (0..count).map(|n| format!("INPUT_N{n}")).collect();
    let line: Vec<String> = vars.iter().map(|v| format!("${v}")).collect();
    let types = vars.iter().map(|v| typed(v, "integer")).collect();
    (format!("sum {}", line.join(" ")), types)
}

/// A computer with Windows whose code page turns no character into
/// another: `reading_tests.rs` has one that does.
const WINDOWS: Option<crate::code_page::Fit> = Some(|_| None);

fn all(line: &str, value: &str) -> Vec<(String, String)> {
    let asked = inputs(line).into_iter();
    asked.map(|i| (i.var, value.to_string())).collect()
}

#[test]
fn a_run_is_refused_for_a_value_that_does_not_fit_and_says_which() {
    let (line, types) = numbers(MAX_TYPED_INPUTS);
    assert_eq!(refusal(&types, &line, &all(&line, "7"), None), None);
    assert_eq!(
        refusal(&types, &line, &all(&line, "seven"), None).unwrap(),
        "N0 must be a whole number, such as 42."
    );
}

#[test]
fn more_typed_inputs_than_are_checked_stop_the_run_whatever_the_values() {
    let (line, types) = numbers(MAX_TYPED_INPUTS + 1);
    let why = refusal(&types, &line, &all(&line, "7"), None).unwrap();
    assert_eq!(
        why,
        "More than 64 of this command's inputs have a type or are required, which is more than \
         Project Transfer checks. Make some of them optional text."
    );
    assert!(too_many(&types) && !too_many(&types[1..]));
    // A computer that only asks reads none of them and leaves it to the
    // one that runs the command.
    assert_eq!(
        asking_problem(&types, &line, &all(&line, "seven"), Os::MacOs),
        None
    );
}

#[test]
fn a_typed_input_written_two_ways_is_one_too_many_for_powershell() {
    let line = "tool $env:INPUT_COUNT; echo $env:INPUT_Count $env:INPUT_DAY";
    let said = |types: &[TypedInput]| written_two_ways(types, &inputs(line));
    assert_eq!(
        said(&[typed("INPUT_COUNT", "integer")]).unwrap(),
        "`INPUT_COUNT` and `INPUT_Count` are one input to PowerShell, which reads names in any \
         case, and one of them has a type or is required. Write the name one way in the \
         command's text."
    );
    let mut required = typed("INPUT_COUNT", "text");
    required.kind = required.kind.required();
    assert!(said(&[required]).is_some());
    assert!(said(&[typed("INPUT_Count", "integer")]).is_some());
    // Without a type on either there is nothing to get around.
    assert_eq!(said(&[typed("INPUT_DAY", "date")]), None);
    assert_eq!(said(&[]), None);
    // The later of three is found too.
    let three = inputs("$INPUT_a $INPUT_A $INPUT_b $INPUT_B");
    assert!(written_two_ways(&[typed("INPUT_B", "integer")], &three).is_some());
}

#[test]
fn only_a_shell_that_reads_names_in_any_case_takes_two_spellings_for_one_input() {
    let line = "tool $env:INPUT_COUNT; echo $env:INPUT_Count";
    let types = [typed("INPUT_COUNT", "integer")];
    let given = vec![
        ("INPUT_COUNT".to_string(), "5".to_string()),
        ("INPUT_Count".to_string(), "five".to_string()),
    ];
    // There, the later value is the one both get, so nothing runs. In sh
    // they are two variables, and only the one given a type is held to it.
    assert_eq!(unfit(&types, line).is_some(), cfg!(windows));
    assert_eq!(refusal(&types, line, &given, None).is_some(), cfg!(windows));
}

/// Windows PowerShell hands a value with a double quote in it to a program
/// in pieces, so one that another computer chose is turned away there, by
/// its input's name and without the value.
#[test]
fn a_value_from_another_computer_that_powershell_would_split_is_refused_on_windows() {
    let line = "git commit -m \"Release $INPUT_MESSAGE\"; node read.js $INPUT_DATA $INPUT_NOTES";
    let types = [typed("INPUT_DATA", "json"), typed("INPUT_NOTES", "file")];
    let given = |message: &str, data: &str| {
        vec![
            ("INPUT_MESSAGE".to_string(), message.to_string()),
            ("INPUT_DATA".to_string(), data.to_string()),
            // A path this computer made, which the rule leaves alone.
            ("INPUT_NOTES".to_string(), "C:\\run files\\".to_string()),
            // No input of the command, so nothing reads it.
            ("INPUT_OTHER".to_string(), "\"".to_string()),
        ]
    };
    let on_windows =
        |message: &str, data: &str| unsent(WINDOWS, &types, line, &given(message, data), None);
    assert_eq!(on_windows("Fix the login page", "[1, 2]"), None);
    assert_eq!(on_windows("C:\\notes\\today", "1"), None);
    let split = on_windows("x\\\" --amend \\\"y", "1").unwrap();
    assert_eq!(
        split,
        "Message can't hold a double quote: the computer that runs this command has Windows, \
         where PowerShell hands a program such a value in pieces, or without its quotes. Leave \
         the quotes out. For text that needs them, the command can take a file instead."
    );
    assert!(!split.contains("amend"), "{split}");
    // One quote joins what follows to the value, and no type is spared:
    // a program would not get this JSON whole either.
    assert!(on_windows("it\"s", "1").is_some());
    let json = on_windows("1.2", "{\"name\": \"Ada Lovelace\"}").unwrap();
    assert!(json.starts_with("Data can't hold a double quote"), "{json}");
    // The script put a space before the value, so its own needs none.
    assert_eq!(
        on_windows("1.2\\", "1").unwrap(),
        "Message can't end with a backslash: the computer that runs this command has Windows, \
         where PowerShell can hand a program such a value joined to the argument after it. \
         Leave the last backslash out."
    );
    // Every other system hands a value over whole.
    assert_eq!(
        unsent(None, &types, line, &given("x\" \"y\\", "1"), None),
        None
    );
}

/// Once a value is sent, the sheet it was typed in is gone.
#[test]
fn a_value_for_a_computer_with_windows_is_held_to_its_rules_before_it_is_sent() {
    let text = InputType::builtin(crate::input_types::TEXT);
    let wrong = |value: &str, there| check_sent(&text, value, there).err();
    for value in ["7!", "a & b", "%PATH%", "say \"hi\"", "C:\\notes\\"] {
        let said = wrong(value, Os::Windows).expect(value);
        // The same words as there, after the input's name.
        let given = [("INPUT_NOTE".to_string(), value.to_string())];
        let there = unsent(WINDOWS, &[], "tool $INPUT_NOTE", &given, None).unwrap();
        assert_eq!(there, format!("Note {said}"));
        assert_eq!(wrong(value, Os::MacOs), None, "{value}");
        assert_eq!(wrong(value, Os::Linux), None, "{value}");
    }
    assert_eq!(wrong("C:\\notes\\today", Os::Windows), None);
    // Only that computer knows what its code page makes of this one.
    assert_eq!(wrong("7\u{ff01}", Os::Windows), None);
    // A type of its own comes first, and what this version can't judge is
    // still held to this.
    let number = InputType::builtin("integer");
    let said = check_sent(&number, "7!", Os::Windows).unwrap_err();
    assert_eq!(said, "must be a whole number, such as 42.");
    let newer = InputType::builtin("phase_of_the_moon");
    assert!(check_sent(&newer, "waxing", Os::Windows).is_ok());
    assert!(check_sent(&newer, "waxing!", Os::Windows).is_err());
}

/// A batch file's line is read by `cmd.exe`, which takes these for its own
/// whatever the script does, so a value that another computer chose holds
/// none of them on Windows.
#[test]
fn a_value_from_another_computer_that_a_batch_file_would_read_as_its_own_is_refused_on_windows() {
    let line = "npm.cmd run $INPUT_TASK; .\\fetch.exe $INPUT_PAGE $INPUT_NOTES";
    let types = [typed("INPUT_PAGE", "url"), typed("INPUT_NOTES", "file")];
    let given = |task: &str, page: &str| {
        vec![
            ("INPUT_TASK".to_string(), task.to_string()),
            ("INPUT_PAGE".to_string(), page.to_string()),
            // A path this computer made.
            ("INPUT_NOTES".to_string(), "C:\\R&D\\100%\\".to_string()),
        ]
    };
    let on_windows =
        |task: &str, page: &str| unsent(WINDOWS, &types, line, &given(task, page), None);
    assert_eq!(on_windows("build", "https://example.com/?page=2"), None);
    assert_eq!(on_windows("a^b (c), d; e=f", "https://example.com/"), None);
    assert_eq!(
        on_windows("R&D", "https://example.com/").unwrap(),
        "Task can't hold `&`: the computer that runs this command has Windows, where a `.cmd` \
         or `.bat` file that the command hands the value to would read it as an instruction, \
         not as text. Leave it out. For text that needs it, the command can take a file \
         instead."
    );
    for (value, read) in [
        ("a|b", '|'),
        ("a<b", '<'),
        ("a -> b", '>'),
        ("50% done", '%'),
        ("a!OS!b", '!'),
        ("Done!", '!'),
    ] {
        let why = on_windows(value, "https://example.com/").unwrap();
        assert!(
            why.starts_with(&format!("Task can't hold `{read}`: ")),
            "{why}"
        );
    }
    // No type is spared: this one fits a web address.
    let page = on_windows("build", "https://example.com/?page=2&sort=name").unwrap();
    assert!(page.starts_with("Page can't hold `&`: "), "{page}");
    assert!(!page.contains("example"), "{page}");
    // What PowerShell would split is said first, as that rule came first.
    let both = on_windows("a&b\"", "https://example.com/").unwrap();
    assert!(both.starts_with("Task can't hold a double quote"), "{both}");
    assert_eq!(unsent(None, &types, line, &given("R&D", "x|y"), None), None);
}
