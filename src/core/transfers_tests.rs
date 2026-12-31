use super::*;

fn preview(tag: u128) -> Preview {
    Preview {
        request: TransferRequest {
            peer: uuid::Uuid::from_u128(tag),
            project: uuid::Uuid::from_u128(tag),
            direction: Direction::Push,
            send_everything: false,
            only_chosen: false,
        },
        folders: Vec::new(),
        left_out: Vec::new(),
        warnings: Vec::new(),
        link: None,
        description: false,
        description_left: false,
        sync: None,
        files_only: false,
        unseen: false,
        in_place: false,
    }
}

#[test]
fn a_stale_preview_is_dropped_and_never_paired_with_a_newer_connection() {
    let mut slot: Slot<&str> = Slot::default();
    let first = slot.reset();
    // Dismissed, then a second prepare starts before the first finishes.
    let second = slot.reset();
    assert!(slot.offer(second, "conn B", preview(2)));
    assert!(!slot.offer(first, "conn A", preview(1)));
    let (conn, p) = slot.take_ready().unwrap();
    assert_eq!((conn, p), ("conn B", preview(2)));
    assert!(slot.take_ready().is_none(), "a preview runs at most once");
}

#[test]
fn dismissing_forgets_the_ready_preview() {
    let mut slot: Slot<&str> = Slot::default();
    let g = slot.reset();
    assert!(slot.offer(g, "conn", preview(1)));
    slot.reset();
    assert!(slot.take_ready().is_none());
    assert!(!slot.offer(g, "late", preview(1)));
}

#[test]
fn a_confirmed_sync_is_remembered_as_a_sync_whichever_way_it_goes() {
    let mut p = preview(3);
    assert_eq!(last_started(&p).kind, TransferKind::Push);
    p.request.direction = Direction::Pull;
    assert_eq!(last_started(&p).kind, TransferKind::Pull);
    p.sync = Some(crate::transfer::sync_count::SyncChoice::from_tally(
        Default::default(),
    ));
    let started = last_started(&p);
    assert_eq!(started.kind, TransferKind::Sync);
    assert_eq!(
        (started.project, started.peer),
        (uuid::Uuid::from_u128(3), uuid::Uuid::from_u128(3))
    );
}

/// `preview(tag)` with one folder, id `folder`.
fn with_folder(tag: u128, folder: u128) -> Preview {
    let mut p = preview(tag);
    p.folders.push(crate::transfer::FolderPreview {
        folder: uuid::Uuid::from_u128(folder),
        newer: ["notes.md".to_string()].into(),
        unticked: ["notes.md".to_string()].into(),
        ..Default::default()
    });
    p
}

fn choice(tag: u128, folder: u128, rel: &str, ticked: bool) -> Choice {
    Choice {
        project: uuid::Uuid::from_u128(tag),
        folder: uuid::Uuid::from_u128(folder),
        rel: rel.into(),
        ticked,
    }
}

#[test]
fn a_tick_is_not_made_again_on_a_line_that_became_something_else() {
    use crate::manifest::{Change, Entry, Kind};
    let line = |change: Change, direction| {
        let mut p = with_folder(1, 7);
        p.request.direction = direction;
        p.folders[0].plan.changes = vec![change];
        p
    };
    let add = || {
        Change::Add(Entry {
            rel: "notes.md".into(),
            kind: Kind::Dir,
        })
    };
    let gone = || Change::RemoveFile("notes.md".into());
    let (push, pull) = (Direction::Push, Direction::Pull);
    for (again, ticked) in [
        (line(add(), push), true),
        (line(gone(), push), false),
        (line(add(), pull), false),
        (line(gone(), pull), false),
    ] {
        let mut slot: Slot<&str> = Slot::default();
        let g = slot.reset();
        assert!(slot.offer(g, "conn", line(add(), push)));
        slot.choose(vec![choice(1, 7, "notes.md", true)]);
        slot.reset();
        let mut again = again;
        slot.apply_choices(&mut again);
        assert_eq!(again.folders[0].unticked.is_empty(), ticked);
    }
}

#[test]
fn lines_ticked_in_a_preview_stay_ticked_when_it_is_compared_again() {
    let mut slot: Slot<&str> = Slot::default();
    let asked = || Asked::One(preview(1).request, false);
    let g = slot.reset();
    slot.ask(asked());
    assert!(slot.offer(g, "conn", with_folder(1, 7)));
    slot.choose(vec![choice(1, 7, "notes.md", true)]);
    slot.choose(vec![choice(1, 7, "drafts", false)]);
    // A choice about another project, or another folder, changes nothing.
    slot.choose(vec![choice(2, 7, "a.md", false)]);
    slot.choose(vec![choice(1, 8, "b.md", false)]);
    let (_, p) = slot.take_ready().unwrap();
    let want: std::collections::BTreeSet<String> = ["drafts".to_string()].into();
    assert_eq!(p.folders[0].unticked, want);

    // Running it forgets them; comparing again keeps them.
    let mut again = with_folder(1, 7);
    slot.apply_choices(&mut again);
    assert_eq!(
        again.folders[0].unticked,
        with_folder(1, 7).folders[0].unticked
    );
    slot.choose(vec![choice(1, 7, "notes.md", true)]);
    slot.reset();
    slot.ask(asked());
    let mut again = with_folder(1, 7);
    slot.apply_choices(&mut again);
    assert!(again.folders[0].unticked.is_empty());

    // Another request starts afresh, and so does closing the preview.
    slot.ask(Asked::One(preview(2).request, false));
    let mut other = with_folder(1, 7);
    slot.apply_choices(&mut other);
    assert_eq!(other.folders[0].unticked.len(), 1);
    slot.ask(asked());
    slot.choose(vec![choice(1, 7, "notes.md", true)]);
    slot.close();
    slot.ask(asked());
    let mut reopened = with_folder(1, 7);
    slot.apply_choices(&mut reopened);
    assert_eq!(reopened.folders[0].unticked.len(), 1);
}
