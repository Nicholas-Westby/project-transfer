use super::*;
use crate::code_page::tests::measured;
use crate::input_types::{InputType, TypedInput};
use crate::run_files::file_inputs;

/// What a host with Windows, called Desk, says of a file's name by the
/// code page `measured` stands for.
fn read(name: &str) -> Option<String> {
    reading_problem(name, Os::Windows, measured, "Desk")
}

/// The copy's name is one odd name in the run's folder. A program that
/// reads its path in the code page gets a path that climbs out of it.
#[test]
fn a_name_that_some_programs_would_read_as_a_path_is_refused() {
    assert_eq!(
        read("a＼．．＼．．＼keys.der").unwrap(),
        "has a slash in its name, as some programs on Desk get it: Windows hands them a \
         backslash for `＼` (U+FF3C) and `.` for `．` (U+FF0E)"
    );
    for (name, why) in [
        ("．．", "has a name that means a folder, as some programs"),
        ("\u{2010}rf", "has a name that starts with a dash"),
        ("．netrc", "has a name that starts with a dot"),
        (
            "notes：hidden.txt",
            "has : in its name, which Windows doesn't allow",
        ),
        (
            "a＂ ＂b.txt",
            "has \" in its name, which Windows doesn't allow",
        ),
        ("report．", "has a name that ends with a dot or a space"),
    ] {
        let said = read(name).unwrap();
        assert!(said.starts_with(why), "{name}: {said}");
    }
    assert_eq!(
        read("left\u{25CB}right.txt").unwrap(),
        "has a name that would reach them in pieces, as some programs on Desk get it: Windows \
         hands them a tab for `\u{25CB}` (U+25CB)"
    );
}

#[test]
fn a_name_that_reads_as_a_plain_name_either_way_is_kept() {
    for name in [
        "report.pdf",
        // Nothing here becomes another character.
        "\u{5831}\u{544A}\u{66F8}.pdf",
        // A space that PowerShell puts quotes around, and a letter.
        "report\u{3000}final.pdf",
        "\u{142}\u{F3}d\u{17A}.txt",
        "a－b.txt",
    ] {
        assert_eq!(read(name), None, "{name}");
    }
    // A computer without Windows reads a name one way.
    assert_eq!(
        reading_problem("a＼．．＼b", Os::Linux, |_| None, "Desk"),
        None
    );
}

#[test]
fn only_a_name_that_holds_up_as_it_is_gets_the_second_reading() {
    let kind = InputType::builtin("files");
    let types = [TypedInput {
        var: "INPUT_NOTES".into(),
        kind,
    }];
    let inputs = file_inputs("show $INPUT_NOTES", &types);
    let named = |var: &'static str, name: &'static str| Named {
        var,
        name,
        size: 1,
        shown: format!("`{name}`"),
    };
    let files = [
        named("INPUT_NOTES", "a.txt"),
        named("INPUT_NOTES", "b＼．．＼c.txt"),
        // Said already by the rules for a name as it is.
        named("INPUT_NOTES", "-x＼y"),
        // No input of the command takes it, which is said elsewhere too.
        named("INPUT_OTHER", "d＼e"),
    ];
    let found = read_by_programs(&inputs, &files, Os::Windows, measured, "Desk");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].var.as_deref(), Some("INPUT_NOTES"));
    assert_eq!(
        found[0].text,
        "`b＼．．＼c.txt` has a slash in its name, as some programs on Desk get it: Windows \
         hands them a backslash for `＼` (U+FF3C) and `.` for `．` (U+FF0E). Rename the file, \
         then try again."
    );
}
