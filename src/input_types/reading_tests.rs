use super::*;
use crate::code_page::tests::measured;
use crate::input_types::TypedInput;
use crate::input_types::limits::unsent;

fn typed(var: &str, id: &str) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    }
}

const LINE: &str = "git commit -m $INPUT_MESSAGE; tar -tf $INPUT_ARCHIVE";

/// What a host with Windows says of these two values from another
/// computer, by the code page `measured` stands for.
fn afar(message: &str, archive: &str) -> Option<String> {
    let types = [typed("INPUT_ARCHIVE", "path")];
    let given = vec![
        ("INPUT_MESSAGE".to_string(), message.to_string()),
        ("INPUT_ARCHIVE".to_string(), archive.to_string()),
    ];
    unsent(Some(measured), &types, LINE, &given, None)
}

/// A program that reads its arguments in the code page gets a quote for
/// each of these, and splits the value as it would at a plain one.
#[test]
fn a_value_that_some_programs_would_get_with_a_quote_in_it_is_refused() {
    assert_eq!(
        afar("a＂ --amend ＂b", "a.tar").unwrap(),
        "Message can't hold `＂` (U+FF02): the computer that runs this command has Windows, \
         where some programs get a double quote in its place, and with it the value in pieces. \
         Leave it out. For text that needs it, the command can take a file instead."
    );
    // A mark on top of a letter is one as much as a character of its own.
    let hidden = afar("Re\u{30E}lease", "a.tar").unwrap();
    assert!(
        hidden.starts_with("Message can't hold the character U+030E: "),
        "{hidden}"
    );
    assert!(afar("6\u{2033} nails", "a.tar").is_some());
    // No type is spared, and the value is never said.
    let path = afar("Release", "a＂b.tar").unwrap();
    assert!(
        path.starts_with("Archive can't hold `＂` (U+FF02): "),
        "{path}"
    );
    assert!(!path.contains("b.tar"), "{path}");
}

#[test]
fn a_value_that_some_programs_would_get_with_a_backslash_at_its_end_is_refused() {
    assert_eq!(
        afar("my notes＼", "a.tar").unwrap(),
        "Message can't end with `＼` (U+FF3C): the computer that runs this command has \
         Windows, where some programs get a backslash in its place, and with it the value \
         joined to the argument after it. Leave it out."
    );
    assert!(afar("a ∖", "a.tar").is_some());
    // Anywhere else it is a backslash as good as a plain one.
    assert_eq!(afar("a＼b ∖ c", "a.tar"), None);
}

/// Such a program can hand the value on to a batch file, or be one that
/// starts others through `cmd.exe`.
#[test]
fn a_value_that_some_programs_would_get_with_a_batch_files_sign_in_it_is_refused() {
    assert_eq!(
        afar("a＆calc", "a.tar").unwrap(),
        "Message can't hold `＆` (U+FF06): the computer that runs this command has Windows, \
         where some programs get `&` in its place, and a `.cmd` or `.bat` file they hand it on \
         to would read it as an instruction, not as text. Leave it out. For text that needs \
         it, the command can take a file instead."
    );
    for sign in ['｜', '＜', '＞', '％', '！'] {
        let said = afar(&format!("a{sign}b c"), "a.tar").unwrap();
        assert!(said.starts_with("Message can't hold "), "{sign}: {said}");
        // No type is spared.
        let said = afar("Release", &format!("a{sign}b.tar")).unwrap();
        assert!(said.starts_with("Archive can't hold "), "{sign}: {said}");
    }
}

/// PowerShell puts quotes around a value for the white space it knows,
/// so only a blank that comes of something else parts a value.
#[test]
fn a_value_that_some_programs_would_get_in_two_is_refused() {
    assert_eq!(
        afar("left\u{25CB}right", "a.tar").unwrap(),
        "Message can't hold `\u{25CB}` (U+25CB): the computer that runs this command has \
         Windows, where some programs get a tab in its place, and with it the value in two \
         pieces. Leave it out."
    );
    // With white space of its own it gets quotes, which hold it together.
    assert_eq!(afar("left \u{25CB}right", "a.tar"), None);
    assert_eq!(afar("left\u{3000}right", "a.tar"), None);
    assert_eq!(afar("left\u{2003}right", "a.tar"), None);
}

/// The type saw one odd name inside the folder. A program that reads the
/// path in the code page gets one that leaves it.
#[test]
fn a_value_must_fit_its_type_as_some_programs_get_it_too() {
    assert_eq!(
        afar("Release", "．．／．．／keys.tar").unwrap(),
        "Archive, as some programs on the computer that runs this command get it, must be a \
         path in the project folder, such as data/report.csv. It steps out of a folder with \
         \"..\". Windows hands them `.` for `．` (U+FF0E) and `/` for `／` (U+FF0F). Leave \
         those characters out."
    );
    let dash = afar("Release", "\u{2010}-checkpoint-action=x").unwrap();
    assert!(dash.contains("It starts with a dash"), "{dash}");
    assert!(dash.ends_with("Windows hands them `-` for `‐` (U+2010). Leave that character out."));
    let drive = afar("Release", "c：／keys.tar").unwrap();
    assert!(drive.contains("It starts with a drive letter."), "{drive}");

    // A look-alike that leaves the path inside the folder is a path.
    assert_eq!(afar("Release", "old／a.tar"), None);
    assert_eq!(afar("Release", "\u{142}\u{F3}d\u{17A}.tar"), None);
    // Text of no type is held to nothing but arriving whole.
    assert_eq!(afar("．．／．．／x and －rf", "a.tar"), None);
    // What doesn't fit as it is gets the type's own words, from the
    // check that every run goes through.
    assert_eq!(afar("Release", "../．．／keys.tar"), None);
}

/// An address is ASCII and nothing else, so one with a look-alike in it is
/// refused as it is written, on every system, and one that fits has no
/// second reading.
#[test]
fn an_ip_address_that_fits_is_read_one_way() {
    let ip = InputType::builtin("ip");
    for odd in [
        "192．168.1.20",
        "fd00：:5",
        "\u{FF11}0.0.0.5",
        "10.0.0.\u{665}",
    ] {
        let why = ip.check(odd, None).unwrap_err();
        assert!(why.starts_with("must be an IP address"), "{odd}: {why}");
    }
    let types = [typed("INPUT_HOST", "ip")];
    for value in ip.valid() {
        let given = vec![("INPUT_HOST".to_string(), value.clone())];
        let said = unsent(Some(measured), &types, "ping $INPUT_HOST", &given, None);
        assert_eq!(said, None, "{value}");
    }
}

#[test]
fn a_link_on_the_way_counts_in_the_second_reading_as_in_the_first() {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(out.path(), dir.path().join("l")).unwrap();
    #[cfg(windows)]
    if std::os::windows::fs::symlink_dir(out.path(), dir.path().join("l")).is_err() {
        // Not every account may make a link.
        return;
    }
    let types = [typed("INPUT_ARCHIVE", "path")];
    let given = |path: &str| vec![("INPUT_ARCHIVE".to_string(), path.to_string())];
    let line = "tar -tf $INPUT_ARCHIVE";
    let on = |path: &str| unsent(Some(measured), &types, line, &given(path), Some(dir.path()));
    // No folder is called `ł`, so the path as written ends at nothing.
    let why = on("\u{142}/a.tar").unwrap();
    assert!(
        why.contains("It passes through a link that leads out of the folder."),
        "{why}"
    );
    assert_eq!(on("\u{142}a/a.tar"), None);
}

#[test]
fn a_computer_without_windows_reads_a_value_one_way() {
    let given = vec![("INPUT_MESSAGE".to_string(), "a＂ ＂b＆c＼".to_string())];
    assert_eq!(unsent(None, &[], LINE, &given, None), None);
}
