use super::*;
use crate::input_types::{InputType, TypedInput};
use std::path::{Path, PathBuf};

fn typed(var: &str, id: &str) -> TypedInput {
    TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    }
}

const LINE: &str = "gh pr create --title \"$INPUT_TITLE\" --body-file \"$INPUT_BODY\" \
                    && cp -R \"$INPUT_SHOTS\"/. docs/shots/";

fn inputs() -> Vec<FileInput> {
    file_inputs(
        LINE,
        &[
            typed("INPUT_TITLE", "line"),
            typed("INPUT_BODY", "file"),
            typed("INPUT_SHOTS", "files"),
        ],
    )
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn texts(problems: &[Problem]) -> Vec<String> {
    problems
        .iter()
        .map(|p| said(std::slice::from_ref(p)))
        .collect()
}

#[test]
fn only_inputs_that_take_files_are_file_inputs_and_each_has_its_place() {
    let found = inputs();
    let vars: Vec<(&str, Files, usize)> = found
        .iter()
        .map(|i| (i.var.as_str(), i.takes, i.place))
        .collect();
    assert_eq!(
        vars,
        [
            ("INPUT_BODY", Files::One, 2),
            ("INPUT_SHOTS", Files::Any, 3)
        ]
    );
    assert_eq!(found[1].label, "Shots");
    assert!(file_inputs("echo $INPUT_X", &[]).is_empty());
}

#[test]
fn the_files_named_are_looked_at_before_anything_is_sent() {
    let dir = tempfile::tempdir().unwrap();
    let body = write(dir.path(), "pr.md", b"# Fix the login page\n");
    let shot = write(dir.path(), "login.png", &[7; 2048]);
    let chosen = vec![
        ("INPUT_BODY".to_string(), vec![body.clone()]),
        ("INPUT_SHOTS".to_string(), vec![shot.clone()]),
    ];
    let locals = gather(&inputs(), &chosen, Os::Linux, Origin::Afar).unwrap();
    assert_eq!(
        locals,
        [
            Local {
                var: "INPUT_BODY".into(),
                path: body,
                name: "pr.md".into(),
                size: 21,
            },
            Local {
                var: "INPUT_SHOTS".into(),
                path: shot,
                name: "login.png".into(),
                size: 2048,
            },
        ]
    );
}

#[test]
fn a_files_input_may_take_none_and_a_file_input_needs_one() {
    let dir = tempfile::tempdir().unwrap();
    let body = write(dir.path(), "pr.md", b"x");
    let none = vec![("INPUT_BODY".to_string(), vec![body.clone()])];
    assert_eq!(
        gather(&inputs(), &none, Os::MacOs, Origin::Afar)
            .unwrap()
            .len(),
        1
    );
    let problems = gather(&inputs(), &[], Os::MacOs, Origin::Afar).unwrap_err();
    assert_eq!(texts(&problems), ["INPUT_BODY: It needs a file."]);
    let two = vec![("INPUT_BODY".to_string(), vec![body.clone(), body])];
    let problems = gather(&inputs(), &two, Os::MacOs, Origin::Afar).unwrap_err();
    assert_eq!(
        texts(&problems)[0],
        "INPUT_BODY: It takes one file, and 2 were given."
    );
}

#[test]
fn every_problem_is_told_at_once_with_the_path_it_is_about() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("shots");
    std::fs::create_dir(&folder).unwrap();
    let gone = dir.path().join("gone.md");
    let chosen = vec![
        ("INPUT_BODY".to_string(), vec![gone.clone()]),
        (
            "INPUT_SHOTS".to_string(),
            vec![folder.clone(), PathBuf::from("shots/a.png")],
        ),
    ];
    let problems = gather(&inputs(), &chosen, Os::Linux, Origin::Afar).unwrap_err();
    assert_eq!(
        texts(&problems),
        [
            format!("INPUT_BODY: There is no file at `{}`.", gone.display()),
            format!(
                "INPUT_SHOTS: `{}` is a folder. Give the full path of each file in it instead.",
                folder.display()
            ),
            "INPUT_SHOTS: `shots/a.png` isn't a full path on this computer. Give it from the \
             top of the disk."
                .to_string(),
        ],
        "a missing file is not also told as a missing input"
    );
}

// Not on Windows, where no file has `:` in its name: `a:b.png` there is
// `b.png` on drive A:, or a stream of the file `a`.
#[cfg(not(windows))]
#[test]
fn names_are_held_to_the_rules_of_the_computer_that_runs_the_command() {
    let dir = tempfile::tempdir().unwrap();
    let colon = write(dir.path(), "a:b.png", b"x");
    let chosen = vec![
        (
            "INPUT_BODY".to_string(),
            vec![write(dir.path(), "pr.md", b"x")],
        ),
        ("INPUT_SHOTS".to_string(), vec![colon.clone()]),
    ];
    assert!(gather(&inputs(), &chosen, Os::MacOs, Origin::Afar).is_ok());
    let problems = gather(&inputs(), &chosen, Os::Windows, Origin::Afar).unwrap_err();
    assert_eq!(
        texts(&problems),
        [format!(
            "INPUT_SHOTS: `{}` has : in its name, which Windows doesn't allow, and the command \
             runs on Windows. Rename the file, then try again.",
            colon.display()
        )]
    );
}

#[test]
fn a_name_is_one_a_command_can_use_safely() {
    for os in [Os::MacOs, Os::Linux, Os::Windows] {
        for bad in [
            "",
            ".",
            "..",
            "a/b",
            "-rf.png",
            "line\nbreak.txt",
            "tab\t.txt",
            ".env",
            ".git",
        ] {
            assert!(name_problem(bad, os).is_some(), "{bad:?} on {os:?}");
        }
        for good in [
            "pr.md",
            "login screen.png",
            "日本語.txt",
            "a.b.c",
            "a-b_c.d",
        ] {
            assert_eq!(name_problem(good, os), None, "{good:?} on {os:?}");
        }
        assert!(name_problem(&"a".repeat(256), os).is_some());
        assert_eq!(name_problem(&"a".repeat(255), os), None);
    }
    for windows_only in ["a\\b", "CON", "nul.txt", "a?b", "end.", "end "] {
        assert!(
            name_problem(windows_only, Os::Windows).is_some(),
            "{windows_only:?}"
        );
        assert_eq!(
            name_problem(windows_only, Os::Linux),
            None,
            "{windows_only:?}"
        );
    }
}

#[test]
fn two_files_of_an_input_need_names_the_disk_there_tells_apart() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    std::fs::create_dir(&a).unwrap();
    std::fs::create_dir(&b).unwrap();
    let body = write(dir.path(), "pr.md", b"x");
    let same = vec![
        ("INPUT_BODY".to_string(), vec![body.clone()]),
        (
            "INPUT_SHOTS".to_string(),
            vec![write(&a, "shot.png", b"1"), write(&b, "shot.png", b"2")],
        ),
    ];
    let problems = gather(&inputs(), &same, Os::Linux, Origin::Afar).unwrap_err();
    assert_eq!(
        texts(&problems),
        [
            "INPUT_SHOTS: 2 files are called `shot.png`. Each needs a name of its own: rename \
          all but one."
        ]
    );
    let cased = vec![
        ("INPUT_BODY".to_string(), vec![body]),
        (
            "INPUT_SHOTS".to_string(),
            vec![write(&a, "Shot.png", b"1"), write(&b, "SHOT.png", b"2")],
        ),
    ];
    assert!(gather(&inputs(), &cased, Os::Linux, Origin::Afar).is_ok());
    let problems = gather(&inputs(), &cased, Os::MacOs, Origin::Afar).unwrap_err();
    assert_eq!(
        texts(&problems),
        [
            "INPUT_SHOTS: `Shot.png` and `SHOT.png` differ only in upper and lower case, which \
          the disk there takes for one name. Rename all but one."
        ]
    );
}

/// Files that are only announced: none is written.
fn announced(files: &[(&str, String, u64)]) -> Vec<Problem> {
    let named: Vec<Named> = files
        .iter()
        .map(|(var, name, size)| Named {
            var,
            name,
            size: *size,
            shown: format!("`{name}`"),
        })
        .collect();
    let count = |var: &str| files.iter().filter(|f| f.0 == var).count();
    rules(&inputs(), &named, count, Os::Linux, Origin::Afar)
}

#[test]
fn a_run_takes_so_many_files_and_bytes() {
    let mut files = vec![("INPUT_BODY", "pr.md".to_string(), 10)];
    files.extend((0..MAX_FILES).map(|n| ("INPUT_SHOTS", format!("{n}.png"), 1)));
    assert_eq!(
        texts(&announced(&files)),
        ["That is 101 files, and a run takes at most 100."]
    );
    let big = [
        ("INPUT_BODY", "pr.md".to_string(), 600_000_000),
        ("INPUT_SHOTS", "a.mov".to_string(), 600_000_000),
    ];
    assert_eq!(
        texts(&announced(&big)),
        ["The files come to 1.2 GB, more than the 1.0 GB a run takes."]
    );
    let huge = [("INPUT_BODY", "pr.md".to_string(), 1_500_000_000)];
    assert_eq!(
        texts(&announced(&huge)),
        ["INPUT_BODY: `pr.md` is 1.5 GB, more than the 1.0 GB a run takes."],
        "said once, not again for the whole"
    );
}

#[test]
fn a_file_for_an_input_that_takes_none_is_refused() {
    let stray = [("INPUT_TITLE", "pr.md".to_string(), 1)];
    assert_eq!(
        texts(&announced(&stray)),
        [
            "INPUT_TITLE: It doesn't take files, so none can be sent for it.",
            "INPUT_BODY: It needs a file.",
        ]
    );
}

#[test]
fn a_file_written_in_place_is_not_unchanged_though_its_size_is() {
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "pr.md", b"abcd");
    let before = std::fs::metadata(&path).unwrap();
    assert!(unchanged(&before, &std::fs::metadata(&path).unwrap()));
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    std::io::Write::write_all(&mut &file, b"WXYZ").unwrap();
    let later = before.modified().unwrap() + std::time::Duration::from_secs(2);
    file.set_modified(later).unwrap();
    let after = std::fs::metadata(&path).unwrap();
    assert_eq!(after.len(), 4);
    assert!(!unchanged(&before, &after));
}
