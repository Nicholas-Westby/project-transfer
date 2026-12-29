//! A paired computer that puts a note in the place of one it sent.
use super::{Action, Fixture, paired, wait_until};
use crate::manifest::{Entry, Kind};
use crate::net::NoteFiles;
use crate::protocol::Response;
use crate::scratchpad::{Author, Change, Delivery, Done, MAX_NOTES, Note};
use tokio::sync::oneshot;
use uuid::Uuid;

fn note(text: &str) -> Note {
    Note {
        name: "Beds".into(),
        text: text.into(),
    }
}

/// `sender` sends a note of `text` to `f`, with a file of so many bytes if
/// there is one, in the place of the note `replaces`.
fn send(
    f: &Fixture,
    sender: &Fixture,
    (text, file): (&str, Option<usize>),
    replaces: Option<Uuid>,
) -> Response {
    let ((room, has_room), (all, came), (reply, answer)) =
        (oneshot::channel(), oneshot::channel(), oneshot::channel());
    let one = |size: usize| Entry {
        rel: "plan.txt".into(),
        kind: Kind::File {
            size: size as u64,
            mtime_ms: 0,
            exec: false,
        },
    };
    let core = f.core.core.clone();
    f.core.runtime.as_ref().unwrap().block_on(async {
        core.note_files_for_peer(NoteFiles {
            peer: paired::id(sender),
            fingerprint: sender.core.core.shared.identity.fingerprint(),
            note: note(text),
            items: file.map(one).into_iter().collect(),
            replaces,
            room,
            came,
            reply,
        });
        let kept = match has_room.await.unwrap() {
            Ok(kept) => kept,
            Err(no) => return *no,
        };
        assert_eq!(kept.is_some(), file.is_some(), "a text needs no folder");
        if let (Some(kept), Some(size)) = (&kept, file) {
            std::fs::write(kept.path.join("plan.txt"), "x".repeat(size)).unwrap();
        }
        // As the one that takes them in does before it says they came.
        drop(kept);
        all.send(()).unwrap();
        answer.await.unwrap()
    })
}

fn received(answer: Response) -> Uuid {
    match answer {
        Response::Scratchpad(Delivery::Received(id)) => id,
        other => panic!("{other:?}"),
    }
}

fn missing(answer: &Response) -> bool {
    matches!(answer, Response::Scratchpad(Delivery::Missing))
}

/// What came of `change`, asked for in the window.
fn asked(f: &Fixture, change: Change) -> Result<Done, String> {
    let request = Uuid::new_v4();
    f.act(Action::Scratchpad(request, change));
    wait_until(&f.core, "the answer", |s| {
        s.scratch_result.as_ref().is_some_and(|r| r.0 == request)
    });
    f.core.state().scratch_result.clone().unwrap().1
}

/// Its user's own edit, or a new note without an id. Returns the note's id.
fn write_here(f: &Fixture, id: Option<Uuid>, text: &str) -> Uuid {
    match asked(f, Change::Save(id, note(text), vec![])) {
        Ok(Done::Saved(id, _)) => id,
        other => panic!("{other:?}"),
    }
}

fn texts(f: &Fixture, id: Uuid) -> Vec<String> {
    let all = f.core.state().scratchpad.clone();
    let e = all.iter().find(|e| e.id == id).unwrap();
    e.versions().map(|v| v.note.text.clone()).collect()
}

#[test]
fn a_computer_replaces_the_notes_it_sent_and_no_others() {
    let (f, desk, laptop) = (Fixture::new(), Fixture::new(), Fixture::new());
    paired::pair(&f, &desk, None, None);
    paired::pair(&f, &laptop, None, None);
    let id = received(send(&f, &desk, ("Mint", None), None));
    let own = write_here(&f, None, "Shopping");
    // One that another computer sent, one of this computer's and one that
    // isn't there all get the same answer.
    assert!(missing(&send(&f, &laptop, ("Peas", None), Some(id))));
    assert!(missing(&send(&f, &desk, ("Peas", None), Some(own))));
    let gone = Some(Uuid::new_v4());
    assert!(missing(&send(&f, &desk, ("Peas", None), gone)));
    assert_eq!(f.core.state().scratchpad.len(), 2);

    assert_eq!(received(send(&f, &desk, ("Basil", None), Some(id))), id);
    assert_eq!(texts(&f, id), ["Mint", "Basil"]);
    // What came anew is on top, and the same again is no other version.
    assert_eq!(f.core.state().scratchpad[0].id, id);
    received(send(&f, &desk, ("Basil", None), Some(id)));
    assert_eq!(texts(&f, id).len(), 2);

    // Also once its user edited it, whose words stay in the note.
    write_here(&f, Some(id), "Basil and thyme");
    received(send(&f, &desk, ("Sage", None), Some(id)));
    assert_eq!(texts(&f, id), ["Mint", "Basil", "Basil and thyme", "Sage"]);
    let now = f.core.state().scratchpad[0].clone();
    assert_eq!(now.now.by.computer(), Some(paired::id(&desk)));
    assert_eq!(now.version(3).unwrap().by, Author::User);
}

#[test]
fn a_full_scratchpad_takes_a_replacement_and_a_closed_one_does_not() {
    let (f, desk) = (Fixture::new(), Fixture::new());
    paired::pair(&f, &desk, None, None);
    let id = received(send(&f, &desk, ("Mint", None), None));
    for n in 1..MAX_NOTES {
        write_here(&f, None, &format!("Bed {n}"));
    }
    let full = send(&f, &desk, ("Peas", None), None);
    assert!(matches!(full, Response::Scratchpad(Delivery::Full)));
    received(send(&f, &desk, ("Basil", None), Some(id)));
    f.act(Action::SetReceiveNotes(false));
    wait_until(&f.core, "the setting", |s| s.me.block_scratchpad);
    let closed = send(&f, &desk, ("Sage", None), Some(id));
    assert!(matches!(closed, Response::Scratchpad(Delivery::Disabled)));
    assert_eq!(texts(&f, id), ["Mint", "Basil"]);
}

#[test]
fn unpairing_takes_what_that_computer_wrote_and_its_way_back_in() {
    let (f, desk) = (Fixture::new(), Fixture::new());
    paired::pair(&f, &desk, None, None);
    let id = received(send(&f, &desk, ("Mint", None), None));
    write_here(&f, Some(id), "Basil");
    received(send(&f, &desk, ("Sage", None), Some(id)));
    let sent = received(send(&f, &desk, ("Peas", None), None));
    f.act(Action::Unpair(paired::id(&desk)));
    wait_until(&f.core, "the note to go", |s| s.scratchpad.len() == 1);
    assert_eq!(texts(&f, id), ["Basil"]);
    paired::pair(&f, &desk, None, None);
    for id in [id, sent] {
        assert!(missing(&send(&f, &desk, ("Thyme", None), Some(id))));
    }
}

/// The question was about the version that showed then.
#[test]
fn a_note_that_was_replaced_meanwhile_is_not_cleared() {
    let (f, desk) = (Fixture::new(), Fixture::new());
    paired::pair(&f, &desk, None, None);
    let id = received(send(&f, &desk, ("Mint", None), None));
    received(send(&f, &desk, ("Basil", None), Some(id)));
    let why = asked(&f, Change::Clear(id, 1)).unwrap_err();
    assert_eq!(why, "The note changed. Review it before clearing it.");
    assert_eq!(texts(&f, id), ["Mint", "Basil"]);
    asked(&f, Change::Clear(id, 2)).unwrap();
    assert!(f.core.state().scratchpad.is_empty());
}

/// An agent that sends its report anew every hour must not fill the disk
/// with the pictures of the ones before, nor with ever more small files, all
/// of which go before the app has quit.
#[test]
fn files_of_earlier_versions_go_once_newer_ones_need_their_room() {
    for (bytes, files) in [(25, 100), (1000, 2)] {
        make_room(bytes, files);
    }
}

fn make_room(bytes: u64, files: u64) {
    let (f, desk) = (Fixture::new(), Fixture::new());
    paired::pair(&f, &desk, None, None);
    f.core.core.shelf.hold(bytes, files);
    let id = received(send(&f, &desk, ("One", Some(10)), None));
    for text in ["Two", "Three", "Four"] {
        received(send(&f, &desk, (text, Some(10)), Some(id)));
    }
    let e = f.core.state().scratchpad[0].clone();
    let has: Vec<_> = e
        .versions()
        .map(|v| (v.files.len(), v.files_gone))
        .collect();
    assert_eq!(has, [(0, true), (0, true), (1, false), (1, false)]);
    for v in e.versions().skip(2) {
        assert!(v.files[0].path.exists());
    }
    // None go for files that wouldn't fit even then.
    f.core.core.shelf.hold(25, files);
    let more = send(&f, &desk, ("Five", Some(30)), Some(id));
    assert!(matches!(more, Response::Scratchpad(Delivery::Refused(_))));
    assert_eq!(f.core.state().scratchpad[0], e);
    // Back without its file, a version says so still.
    asked(&f, Change::BringBack(id, 1)).unwrap();
    let now = f.core.state().scratchpad[0].now.clone();
    assert_eq!((&now.note.text[..], now.files_gone), ("One", true));
}

/// A frame of the window that is being drawn has the notes as they were, and
/// so their files.
#[test]
fn no_more_files_go_than_newer_ones_need_also_while_a_frame_is_drawn() {
    let (f, desk) = (Fixture::new(), Fixture::new());
    paired::pair(&f, &desk, None, None);
    f.core.core.shelf.hold(35, 100);
    let id = received(send(&f, &desk, ("One", Some(10)), None));
    for text in ["Two", "Three"] {
        received(send(&f, &desk, (text, Some(10)), Some(id)));
    }
    let frame = f.core.state().clone();
    let drawn = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        drop(frame);
    });
    received(send(&f, &desk, ("Four", Some(10)), Some(id)));
    drawn.join().unwrap();
    let e = f.core.state().scratchpad[0].clone();
    let gone: Vec<bool> = e.versions().map(|v| v.files_gone).collect();
    assert_eq!(gone, [true, false, false, false]);
}
