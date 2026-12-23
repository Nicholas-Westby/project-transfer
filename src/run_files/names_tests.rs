use super::*;
use crate::code_page::tests::measured;
use crate::input_types::{InputType, TypedInput};
use crate::run_files::{Origin, file_inputs, gather, rules};

/// What a host with Windows, called Desk, says of a file's name by the
/// code page `measured` stands for.
fn read(name: &str) -> Option<String> {
    reading_problem(name, Os::Windows, Origin::Afar, measured, "Desk")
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

/// Such a program can hand the path on to a batch file.
#[test]
fn a_name_another_computer_chose_holds_no_look_alike_of_a_batch_files_sign() {
    assert_eq!(
        read("Q＆A.txt").unwrap(),
        "has & in its name, which a `.cmd` or `.bat` file would read as an instruction, and \
         the command runs on Windows, as some programs on Desk get it: Windows hands them `&` \
         for `＆` (U+FF06)"
    );
    for name in ["100％.txt", "Done！.txt"] {
        assert!(read(name).is_some(), "{name}");
    }
    // Its own user's files may hold the plain ones too.
    for name in ["Q＆A.txt", "Q&A 100％.txt", "Q&A－2.txt"] {
        let own = reading_problem(name, Os::Windows, Origin::Here, measured, "this computer");
        assert_eq!(own, None, "{name}");
    }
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
        reading_problem("a＼．．＼b", Os::Linux, Origin::Afar, |_| None, "Desk"),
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
        named("INPUT_NOTES", "Q&A＆.txt"),
        // No input of the command takes it, which is said elsewhere too.
        named("INPUT_OTHER", "d＼e"),
    ];
    let found = read_by_programs(&inputs, &files, Os::Windows, Origin::Afar, measured, "Desk");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].var.as_deref(), Some("INPUT_NOTES"));
    assert_eq!(
        found[0].text,
        "`b＼．．＼c.txt` has a slash in its name, as some programs on Desk get it: Windows \
         hands them a backslash for `＼` (U+FF3C) and `.` for `．` (U+FF0E). Rename the file, \
         then try again."
    );
}

/// `cmd.exe` reads these in the path a batch file gets as its own, inside
/// quotes too for `%` and `!`, whatever the command's text does about it.
#[test]
fn a_name_another_computer_chose_holds_nothing_a_batch_file_would_run() {
    let kind = InputType::builtin("files");
    let types = [TypedInput {
        var: "INPUT_NOTES".into(),
        kind,
    }];
    let inputs = file_inputs("show.cmd $INPUT_NOTES", &types);
    let found = |name: &str, os, origin| {
        let file = Named {
            var: "INPUT_NOTES",
            name,
            size: 1,
            shown: format!("`{name}`"),
        };
        let problems = rules(&inputs, &[file], |_| 1, os, origin);
        crate::run_files::said(&problems)
    };
    for (name, read) in [
        ("a&ver&.txt", '&'),
        ("%OS%.txt", '%'),
        ("a!OS!b.txt", '!'),
        ("Q&A 100%.pdf", '&'),
        ("half%20done.txt", '%'),
    ] {
        assert_eq!(
            found(name, Os::Windows, Origin::Afar),
            format!(
                "INPUT_NOTES: `{name}` has {read} in its name, which a `.cmd` or `.bat` file \
                 would read as an instruction, and the command runs on Windows. Rename the \
                 file, then try again."
            )
        );
        // These are usual names, and its own user may use them.
        assert_eq!(found(name, Os::Windows, Origin::Here), "");
        // No other system has such a program.
        for os in [Os::MacOs, Os::Linux] {
            assert_eq!(found(name, os, Origin::Afar), "");
        }
    }
    // Windows keeps these out of names altogether, which is said instead.
    let why = found("a|b.txt", Os::Windows, Origin::Afar);
    assert!(why.contains("which Windows doesn't allow"), "{why}");
    // What `cmd.exe` only leaves out or splits at runs nothing.
    let plain = "caret^hat, (a) b=c.txt";
    assert_eq!(found(plain, Os::Windows, Origin::Afar), "");
}

/// Said before anything travels, where the asking computer can tell.
#[test]
fn a_name_a_batch_file_would_run_is_said_before_the_file_is_sent() {
    let dir = tempfile::tempdir().unwrap();
    let notes = dir.path().join("Q&A.md");
    std::fs::write(&notes, b"x").unwrap();
    let kind = InputType::builtin("file");
    let var = "INPUT_NOTES".to_string();
    let types = [TypedInput {
        var: var.clone(),
        kind,
    }];
    let inputs = file_inputs("show.cmd $INPUT_NOTES", &types);
    let chosen = [(var, vec![notes.clone()])];
    let problems = gather(&inputs, &chosen, Os::Windows, Origin::Afar).unwrap_err();
    assert_eq!(problems.len(), 1);
    let shown = format!("`{}` has & in its name, ", notes.display());
    assert!(problems[0].text.starts_with(&shown), "{problems:?}");
    assert!(gather(&inputs, &chosen, Os::Windows, Origin::Here).is_ok());
    assert!(gather(&inputs, &chosen, Os::Linux, Origin::Afar).is_ok());
}
