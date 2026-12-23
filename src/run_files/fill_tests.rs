use super::super::{FileInput, Origin, Store, file_inputs};
use super::*;
use crate::input_types::{InputType, TypedInput};
use crate::protocol::{FILES_END, SentFile};

fn inputs() -> Vec<FileInput> {
    let typed = |var: &str, id: &str| TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    };
    file_inputs(
        "make-pr --body \"$INPUT_BODY\" --shots \"$INPUT_SHOTS\"",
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

#[test]
fn copying_stops_between_files_when_its_user_stops_the_run() {
    let home = tempfile::tempdir().unwrap();
    let here = tempfile::tempdir().unwrap();
    let local = |var: &str, name: &str, text: &str| {
        let path = here.path().join(name);
        std::fs::write(&path, text).unwrap();
        Local {
            var: var.into(),
            path,
            name: name.into(),
            size: text.len() as u64,
        }
    };
    let locals = vec![
        local("INPUT_BODY", "pr.md", "# Fix"),
        local("INPUT_SHOTS", "login.png", "png"),
    ];
    let store = Store::open(home.path());
    let announced = [
        sent("INPUT_BODY", "pr.md", 5),
        sent("INPUT_SHOTS", "login.png", 3),
    ];
    let folder = store
        .room(&inputs(), &announced, "this computer", Origin::Here)
        .unwrap();
    let mut heard = Vec::new();
    let copied = folder.copy_in(&locals, |done| {
        heard.push(done);
        done == 0
    });
    assert_eq!(copied, Ok(Copied::Stopped));
    assert_eq!(heard, [0, 5], "told of the bytes in before each file");
    let shots = std::path::PathBuf::from(&folder.values()[1].1);
    assert!(
        !shots.join("login.png").exists(),
        "none copied once stopped"
    );
}

#[tokio::test]
async fn a_sender_that_trickles_is_taken_for_gone() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let folder = store
        .room(
            &inputs(),
            &[sent("INPUT_BODY", "pr.md", 5)],
            "Desk",
            Origin::Afar,
        )
        .unwrap();
    let (mut asker, mut host) = tokio::io::duplex(64);
    // A byte at a time, each well within the wait for one, and all of
    // them far slower than any network.
    tokio::spawn(async move {
        for b in b"# Fix" {
            if asker.write_all(&[*b]).await.is_err() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    });
    let lost = folder.receive(&mut host, Duration::from_millis(400)).await;
    let Err(Unkept::Lost(why)) = lost else {
        panic!("{lost:?}")
    };
    assert!(why.starts_with("the files came too slowly: "), "{why}");
}

#[tokio::test]
async fn what_this_computer_couldnt_keep_names_it() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let folder = store
        .room(
            &inputs(),
            &[sent("INPUT_BODY", "pr.md", 5)],
            "Desk",
            Origin::Afar,
        )
        .unwrap();
    // The folder for the input is gone, so the file can't be made.
    let body = std::path::PathBuf::from(&folder.values()[0].1);
    std::fs::remove_dir_all(body.parent().unwrap()).unwrap();
    let (mut asker, mut host) = tokio::io::duplex(64);
    asker.write_all(b"# Fix").await.unwrap();
    asker.write_all(&[FILES_END]).await.unwrap();
    let refused = folder.receive(&mut host, Duration::from_secs(5)).await;
    let Err(Unkept::Refused(why)) = refused else {
        panic!("{refused:?}")
    };
    assert!(why.starts_with("Desk couldn't keep `pr.md`: "), "{why}");
}

#[test]
fn a_copys_path_is_counted_as_windows_counts_it() {
    let root = r"C:\Users\me\AppData\Local\Project Transfer\run-files";
    // `<root>\abcdef12\3\日本.png`
    assert_eq!(
        super::super::store::copy_path_len(root, 3, "日本.png"),
        root.len() + 1 + 8 + 1 + 1 + 1 + 6
    );
}

#[tokio::test]
async fn every_byte_without_the_end_is_a_run_given_up() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    for end in [None, Some(b'x')] {
        let folder = store
            .room(
                &inputs(),
                &[sent("INPUT_BODY", "pr.md", 5)],
                "Desk",
                Origin::Afar,
            )
            .unwrap();
        let (mut asker, mut host) = tokio::io::duplex(64);
        asker.write_all(b"# Fix").await.unwrap();
        if let Some(end) = end {
            asker.write_all(&[end]).await.unwrap();
        }
        // As the sender does once it finds a file changed.
        drop(asker);
        let lost = folder.receive(&mut host, Duration::from_secs(5)).await;
        assert!(matches!(lost, Err(Unkept::Lost(_))), "{end:?}: {lost:?}");
    }
}
