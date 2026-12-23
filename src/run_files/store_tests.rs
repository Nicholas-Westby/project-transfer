use super::super::{Local, MAX_BYTES, Unkept, file_inputs, said};
use super::*;
use crate::input_types::{InputType, TypedInput};
use crate::protocol::FILES_END;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

const LINE: &str = "make-pr --body \"$INPUT_BODY\" --shots \"$INPUT_SHOTS\"";

fn inputs() -> Vec<FileInput> {
    let typed = |var: &str, id: &str| TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    };
    file_inputs(
        LINE,
        &[typed("INPUT_BODY", "file"), typed("INPUT_SHOTS", "files")],
    )
}

fn sent(var: &str, name: &str, size: u64) -> SentFile {
    SentFile {
        var: var.into(),
        name: name.into(),
        size,
    }
}

fn two() -> Vec<SentFile> {
    vec![
        sent("INPUT_BODY", "pr.md", 5),
        sent("INPUT_SHOTS", "login.png", 3),
    ]
}

#[test]
fn each_input_gets_a_folder_and_the_command_a_path_in_it() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let folder = store
        .room(
            &inputs(),
            &[sent("INPUT_BODY", "pr.md", 5)],
            "this computer",
            Origin::Here,
        )
        .unwrap();
    let values = folder.values();
    let root = home.path().join(FOLDER);
    let run = std::fs::read_dir(&root)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(
        values,
        [
            (
                "INPUT_BODY".to_string(),
                run.join("1").join("pr.md").to_string_lossy().into_owned()
            ),
            (
                "INPUT_SHOTS".to_string(),
                run.join("2").to_string_lossy().into_owned()
            ),
        ],
        "a files input that got none still has its folder"
    );
    assert!(run.join("2").is_dir());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&run).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "only this user opens it");
    }
    drop(folder);
    assert!(!run.exists(), "gone with the run");
    assert!(root.exists());
}

#[test]
fn room_is_kept_until_the_run_is_over() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let first = store
        .room(&inputs(), &two(), "this computer", Origin::Here)
        .unwrap();
    assert_eq!(store.waiting(), 8);
    let second = store
        .room(&inputs(), &two(), "this computer", Origin::Here)
        .unwrap();
    assert_eq!(store.waiting(), 16);
    drop(first);
    assert_eq!(store.waiting(), 8);
    drop(second);
    assert_eq!(store.waiting(), 0);
}

#[test]
fn a_computer_holds_only_so_much_for_runs_at_once() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let big = |n| vec![sent("INPUT_BODY", &format!("{n}.mov"), MAX_BYTES)];
    // Their bytes are only kept, never written, so a small disk serves.
    let mut held = Vec::new();
    for n in 0..4 {
        match store.room(&inputs(), &big(n), "this computer", Origin::Here) {
            Ok(folder) => held.push(folder),
            // A disk without 2 GB free says so first.
            Err(p) => {
                assert!(said(&p).starts_with("The disk there has"), "{}", said(&p));
                return;
            }
        }
    }
    let problems = store
        .room(&inputs(), &big(4), "this computer", Origin::Here)
        .unwrap_err();
    assert_eq!(
        said(&problems),
        "This computer already holds 4.0 GB of files for other runs, and keeps at most 4.0 GB \
         at once. Try again once those runs have ended."
    );
}

#[test]
fn files_that_break_the_rules_get_no_folder() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let problems = store
        .room(
            &inputs(),
            &[sent("INPUT_SHOTS", "..", 1)],
            "this computer",
            Origin::Here,
        )
        .unwrap_err();
    assert_eq!(
        said(&problems),
        "INPUT_BODY: It needs a file. INPUT_SHOTS: `..` has a name that means a folder. \
         Rename the file, then try again."
    );
    assert_eq!(store.waiting(), 0);
    assert!(!home.path().join(FOLDER).exists());
}

#[test]
fn what_an_earlier_start_left_goes() {
    let home = tempfile::tempdir().unwrap();
    let left = home.path().join(FOLDER).join("abcd1234").join("1");
    std::fs::create_dir_all(&left).unwrap();
    std::fs::write(left.join("pr.md"), "old").unwrap();
    let _store = Store::open(home.path());
    assert!(!home.path().join(FOLDER).exists());
}

#[tokio::test]
async fn the_bytes_of_each_file_land_in_its_place() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let folder = store
        .room(&inputs(), &two(), "this computer", Origin::Here)
        .unwrap();
    let (mut asker, mut host) = tokio::io::duplex(64);
    let send = tokio::spawn(async move {
        asker.write_all(b"hello").await.unwrap();
        asker.write_all(b"png").await.unwrap();
        asker.write_all(&[FILES_END]).await.unwrap();
        asker
    });
    folder
        .receive(&mut host, Duration::from_secs(5))
        .await
        .unwrap();
    send.await.unwrap();
    let values = folder.values();
    assert_eq!(std::fs::read(&values[0].1).unwrap(), b"hello");
    let shots = std::path::Path::new(&values[1].1);
    assert_eq!(std::fs::read(shots.join("login.png")).unwrap(), b"png");
}

#[tokio::test]
async fn an_asker_that_stops_sending_loses_the_run() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let folder = store
        .room(&inputs(), &two(), "this computer", Origin::Here)
        .unwrap();
    let (mut asker, mut host) = tokio::io::duplex(64);
    asker.write_all(b"hel").await.unwrap();
    drop(asker);
    let lost = folder.receive(&mut host, Duration::from_secs(5)).await;
    assert_eq!(
        lost,
        Err(Unkept::Lost(
            "the connection closed before the files were all sent".into()
        ))
    );
    let (_quiet, mut host) = tokio::io::duplex(64);
    let lost = folder.receive(&mut host, Duration::from_millis(50)).await;
    assert!(matches!(lost, Err(Unkept::Lost(why)) if why.starts_with("nothing came for")));
}

/// A name the disk folds into another one, such as the two ways to write
/// an accented letter on a Mac: the bytes still all come, to stay in step.
#[cfg(unix)]
#[tokio::test]
async fn a_file_that_would_take_another_ones_place_is_not_written_over_it() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let files = vec![
        sent("INPUT_BODY", "pr.md", 1),
        sent("INPUT_SHOTS", "a.png", 2),
        sent("INPUT_SHOTS", "b.png", 2),
    ];
    let folder = store
        .room(&inputs(), &files, "this computer", Origin::Here)
        .unwrap();
    let shots = std::path::PathBuf::from(&folder.values()[1].1);
    // As if the disk took `b.png` for `a.png`'s name.
    std::os::unix::fs::symlink(shots.join("a.png"), shots.join("b.png")).unwrap();
    let (mut asker, mut host) = tokio::io::duplex(64);
    asker.write_all(b"xAAyy").await.unwrap();
    asker.write_all(&[FILES_END]).await.unwrap();
    let refused = folder.receive(&mut host, Duration::from_secs(5)).await;
    let Err(Unkept::Refused(why)) = refused else {
        panic!("{refused:?}")
    };
    assert!(
        why.starts_with("`b.png` has the same name as another file"),
        "{why}"
    );
    assert_eq!(std::fs::read(shots.join("a.png")).unwrap(), b"AA");
}

#[test]
fn files_from_this_computer_are_copied_in() {
    let home = tempfile::tempdir().unwrap();
    let here = tempfile::tempdir().unwrap();
    let body = here.path().join("pr.md");
    std::fs::write(&body, "# Fix").unwrap();
    let locals = vec![Local {
        var: "INPUT_BODY".into(),
        path: body.clone(),
        name: "pr.md".into(),
        size: 5,
    }];
    let store = Store::open(home.path());
    let folder = store
        .room(
            &inputs(),
            &[sent("INPUT_BODY", "pr.md", 5)],
            "this computer",
            Origin::Here,
        )
        .unwrap();
    folder.copy_in(&locals, |_| true).unwrap();
    assert_eq!(std::fs::read(&folder.values()[0].1).unwrap(), b"# Fix");
    // It grew between the look and the copy.
    std::fs::write(&body, "# Fix it").unwrap();
    let again = store
        .room(
            &inputs(),
            &[sent("INPUT_BODY", "pr.md", 5)],
            "this computer",
            Origin::Here,
        )
        .unwrap();
    assert_eq!(
        again.copy_in(&locals, |_| true).unwrap_err(),
        format!(
            "`{}` changed as it was copied. Run the command again.",
            body.display()
        )
    );
}
