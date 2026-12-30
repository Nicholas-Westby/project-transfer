use super::*;
use crate::input_types::{InputType, TypedInput};
use crate::model::Os;
use crate::pictures::samples::{quarters, stored};
use crate::pictures::still::Ask;
use crate::protocol::RunOf;
use crate::run_files::{Local, Origin, Store, file_inputs, gather};
use image::ImageFormat;
use tempfile::TempDir;
use uuid::Uuid;

const LINE: &str = "make-pr --body \"$INPUT_BODY\" --shots \"$INPUT_SHOTS\"";

/// The body of a pull request and `shots` screenshots, chosen for a run,
/// and the folder that has their copies.
struct Run {
    _dir: TempDir,
    chosen: Vec<(String, Vec<PathBuf>)>,
    locals: Vec<Local>,
    folder: RunFolder,
}

fn run(shots: usize) -> Run {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str| {
        let path = dir.path().join(name);
        std::fs::write(&path, name).unwrap();
        path
    };
    let shots = (0..shots).map(|n| write(&format!("shot-{n}.png")));
    let chosen = vec![
        ("INPUT_BODY".to_string(), vec![write("pr.md")]),
        ("INPUT_SHOTS".to_string(), shots.collect()),
    ];
    let typed = |var: &str, id: &str| TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    };
    let types = [typed("INPUT_BODY", "file"), typed("INPUT_SHOTS", "files")];
    let inputs = file_inputs(LINE, &types);
    let locals = gather(&inputs, &chosen, Os::current(), Origin::Here).unwrap();
    let sent: Vec<SentFile> = locals
        .iter()
        .map(|l| SentFile {
            var: l.var.clone(),
            name: l.name.clone(),
            size: l.size,
        })
        .collect();
    let store = Store::open(&dir.path().join("home"));
    let folder = store.room(&inputs, &sent, "this computer", Origin::Here);
    let folder = folder.unwrap();
    folder.copy_in(&locals, |_| true).unwrap();
    Run {
        _dir: dir,
        chosen,
        locals,
        folder,
    }
}

fn listed(files: &Files) -> Vec<(&str, &str, Option<u64>)> {
    let each = files.listed.iter();
    each.map(|f| (&*f.input, &*f.name, f.size)).collect()
}

/// It is read from the copy, as the command gets it, and once more from
/// where its user has it where the copy may be gone by then.
#[test]
fn files_of_a_run_here_are_known_by_their_names_and_where_its_user_has_them() {
    let run = run(2);
    let files = Files::chosen(&run.folder, &run.chosen);
    let both = [
        ("INPUT_BODY", "pr.md", Some(5)),
        ("INPUT_SHOTS", "shot-0.png", Some(10)),
        ("INPUT_SHOTS", "shot-1.png", Some(10)),
    ];
    assert_eq!(listed(&files), both);
    let copies: Vec<PathBuf> = run.folder.copies().map(|(_, at)| at).collect();
    let own = run.chosen.iter().flat_map(|(_, paths)| paths);
    for ((unread, copy), own) in files.unread.iter().zip(copies).zip(own) {
        assert_eq!((&unread.at, unread.own.as_ref()), (&copy, Some(own)));
        assert!(unread.seen.is_none());
    }
}

/// The system's own decoders never get what nobody here asked to see.
#[test]
fn files_of_another_computer_are_read_by_this_app_alone() {
    let run = run(1);
    let body = run.folder.copies().next().unwrap().1;
    let looked_at = Arc::new(Preview::of_file(&body, Ask::USER));
    let files = Files::sent(Some(&run.folder), &[(body, looked_at.clone())]);
    assert_eq!(files.listed.len(), 2);
    assert!(files.unread.iter().all(|f| f.own.is_none()));
    let seen: Vec<_> = files.unread.iter().map(|f| f.seen.clone()).collect();
    assert_eq!(seen, [Some(looked_at), None]);
    assert!(Files::sent(None, &[]).listed.is_empty());
}

/// Many runs of a command can wait for each other.
#[tokio::test]
async fn what_its_user_saw_waits_for_the_run_no_larger_than_it_is_kept() {
    let image = quarters([1_200, 900], [[90; 3], [200; 3], [9; 3], [40; 3]]);
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("plan.png");
    std::fs::write(&at, stored(&image, ImageFormat::Png)).unwrap();
    let shown = Arc::new(Preview::of_file(&at, Ask::USER));
    let kept = smaller(vec![(at.clone(), shown.clone())]).await;
    let [(path, small)] = kept.as_slice() else {
        panic!("{} files", kept.len())
    };
    assert_eq!(*path, at);
    assert_eq!(**small, shown.for_history());
    assert!(small.bytes() < shown.bytes() / 4);
    assert!(smaller(Seen::new()).await.is_empty());
}

#[test]
fn files_that_go_to_another_computer_are_listed_too() {
    let run = run(1);
    let ask = RemoteAsk {
        peer: Uuid::new_v4(),
        run: RunOf {
            project: Uuid::new_v4(),
            command: Uuid::new_v4(),
            chain: None,
            inputs: vec![],
        },
        files: run.locals.clone(),
    };
    let files = Files::asked(&ask);
    assert_eq!(files.listed.len(), 2);
    for (unread, local) in files.unread.iter().zip(&run.locals) {
        assert_eq!(unread.at, local.path);
        assert_eq!(unread.own.as_ref(), Some(&local.path));
    }
}

#[test]
fn only_the_first_files_of_a_run_get_a_preview() {
    let run = run(PREVIEWS + 3);
    let files = Files::chosen(&run.folder, &run.chosen);
    assert_eq!(files.listed.len(), PREVIEWS + 4);
    assert_eq!(files.unread.len(), PREVIEWS);
    let has = |f: &PastFile| matches!(f.kept(), Kept::Soon);
    assert!(files.listed[..PREVIEWS].iter().all(has));
    let none = |f: &PastFile| matches!(f.kept(), Kept::Nothing);
    assert!(files.listed[PREVIEWS..].iter().all(none));
}
