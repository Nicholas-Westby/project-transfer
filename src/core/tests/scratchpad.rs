use super::{Fixture, paired};
use crate::protocol::Response;
use crate::scratchpad::{Delivery, Note};

#[test]
fn only_a_live_pairing_can_deliver_valid_notes_and_only_within_its_limit() {
    let f = Fixture::new();
    let sender = Fixture::new();
    let id = paired::id(&sender);
    let key = sender.core.core.shared.identity.fingerprint();
    let submit = |fingerprint: &str, text: &str| {
        let note = Note {
            name: "Reminders".into(),
            text: text.into(),
        };
        f.core
            .runtime
            .as_ref()
            .unwrap()
            .block_on(f.core.core.receive_note(id, fingerprint, note))
    };
    assert!(matches!(submit(&key, "hello"), Response::Refused { .. }));
    paired::pair(&f, &sender, None, None);
    assert!(matches!(submit("old", "hello"), Response::Refused { .. }));
    assert!(matches!(
        submit(&key, "\0"),
        Response::Scratchpad(Delivery::Invalid)
    ));
    assert!(f.core.state().scratchpad.is_empty());
    for _ in 0..10 {
        assert!(matches!(
            submit(&key, "hello"),
            Response::Scratchpad(Delivery::Received(_))
        ));
    }
    assert!(matches!(
        submit(&key, "again"),
        Response::Scratchpad(Delivery::Later(_))
    ));
    assert_eq!(f.core.state().scratchpad.len(), 10);
}

#[test]
fn clear_all_checks_the_whole_list_again_under_the_write_lock() {
    use super::{Action, wait_until};
    use crate::scratchpad::{Change, Done};
    use uuid::Uuid;

    let f = Fixture::new();
    let edit = |change| {
        let request = Uuid::new_v4();
        f.act(Action::Scratchpad(request, change));
        wait_until(&f.core, "scratchpad to reply", |s| {
            s.scratch_result.as_ref().is_some_and(|r| r.0 == request)
        });
        f.core.state().scratch_result.clone().unwrap().1
    };
    let save = |id, name: &str| {
        edit(Change::Save(
            id,
            Note {
                name: name.into(),
                text: "Plants".into(),
            },
            vec![],
        ))
        .unwrap()
    };
    let Done::Saved(id, 1) = save(None, "Mint") else {
        panic!()
    };
    save(None, "Lettuce");
    let notes = || f.core.state().scratchpad.clone();
    let shown = notes();
    save(None, "Tomatoes");
    assert!(edit(Change::ClearAll(shown)).is_err());
    assert_eq!(notes().len(), 3);

    let shown = notes();
    save(Some(id), "Basil");
    assert!(edit(Change::ClearAll(shown)).is_err());
    assert_eq!(notes().len(), 3);
    assert_eq!(notes()[2].now.note.name, "Basil");
    assert_eq!(notes()[2].earlier[0].note.name, "Mint");
    assert_eq!(edit(Change::ClearAll(notes())), Ok(Done::Cleared));
    assert!(notes().is_empty());
}

/// A program that keeps trying to save into a full scratchpad changes
/// nothing, so it must not keep the user from clearing it.
#[test]
fn a_save_that_is_refused_leaves_clear_all_as_it_was_asked() {
    use super::{Action, wait_until};
    use crate::scratchpad::{Change, Done, MAX_NOTES};
    use uuid::Uuid;

    let f = Fixture::new();
    let edit = |change| {
        let request = Uuid::new_v4();
        f.act(Action::Scratchpad(request, change));
        wait_until(&f.core, "scratchpad to reply", |s| {
            s.scratch_result.as_ref().is_some_and(|r| r.0 == request)
        });
        f.core.state().scratch_result.clone().unwrap().1
    };
    let note = |n: usize| Note {
        name: format!("Bed {n}"),
        text: "Mint".into(),
    };
    for n in 0..MAX_NOTES {
        edit(Change::Save(None, note(n), vec![])).unwrap();
    }
    let shown = f.core.state().scratchpad.clone();
    assert!(
        edit(Change::Save(None, note(MAX_NOTES), vec![])).is_err(),
        "full"
    );
    let gone = Some(Uuid::new_v4());
    assert!(
        edit(Change::Save(gone, note(0), vec![])).is_err(),
        "no such note"
    );
    assert_eq!(edit(Change::ClearAll(shown)), Ok(Done::Cleared));
    assert!(f.core.state().scratchpad.is_empty());
}

/// Its files can take hours to come, so what lets a note in is asked for
/// as long as they do.
#[test]
fn files_on_their_way_stop_once_their_sender_may_add_no_note() {
    use crate::manifest::{Entry, Kind};
    use tokio::sync::oneshot;
    let (f, sender) = (Fixture::new(), Fixture::new());
    paired::pair(&f, &sender, None, None);
    let ((room, has_room), (_all, came), (reply, answer)) =
        (oneshot::channel(), oneshot::channel(), oneshot::channel());
    let kind = Kind::File {
        size: 1,
        mtime_ms: 0,
        exec: false,
    };
    let core = f.core.core.clone();
    f.core.runtime.as_ref().unwrap().block_on(async {
        core.note_files_for_peer(crate::net::NoteFiles {
            peer: paired::id(&sender),
            fingerprint: sender.core.core.shared.identity.fingerprint(),
            note: Note {
                name: "Beds".into(),
                text: String::new(),
            },
            items: vec![Entry {
                rel: "plan.txt".into(),
                kind,
            }],
            replaces: None,
            room,
            came,
            reply,
        });
        let kept = has_room.await.unwrap().unwrap();
        assert!(kept.unwrap().path.exists());
        core.shared.settings.write().await.block_scratchpad = true;
        let within = std::time::Duration::from_secs(20);
        let end = tokio::time::timeout(within, answer).await;
        assert!(end.expect("it was still taken in").is_err());
    });
    assert!(f.core.state().scratchpad.is_empty());
}
