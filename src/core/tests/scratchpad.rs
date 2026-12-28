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
    let Done::Saved(id) = save(None, "Mint") else {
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
    assert_eq!(notes()[2].note.name, "Basil");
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
