//! Which list the cards on a project's page show, and with which ticks, as the
//! next check, a preview or another computer comes in between.

use crate::cards::{asked, click, names};
use crate::ui_support::shots::home::listed;
use crate::ui_support::{FakeBackend, sample_preview, ui_harness};
use egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, TransferState};
use project_transfer::transfer::changed::Edit;
use project_transfer::transfer::listed::{Listed, Listing};
use project_transfer::ui::{App, Backend};
use project_transfer::viewer::Copies;
use std::sync::Arc;

type H = Harness<'static, App>;

const NEW: &str = "aaa-new.txt";

/// The next check finds something else.
fn found(fake: &FakeBackend, h: &mut H, change: impl Fn(&mut Listing)) {
    fake.update(|s| {
        let id = s.projects[0].id;
        let c = s.changes.checked.get_mut(&id).unwrap();
        change(Arc::make_mut(&mut c.list));
    });
    h.run_ok();
}

fn one_more(l: &mut Listing) {
    let one = Listed {
        rel: NEW.into(),
        edit: Edit::Added,
        ..l.here[0].clone()
    };
    l.here.insert(0, one);
}

fn shows(h: &H, words: &str) -> bool {
    h.query_all_by_label_contains(words).next().is_some()
}

/// A preview of what `fake` was asked for opens, and closes as `then` says.
fn reviewed(fake: &FakeBackend, h: &mut H, then: &[TransferState]) {
    let mut p = sample_preview(&fake.snapshot());
    p.request = asked(fake).0;
    for state in std::iter::once(TransferState::Ready(p)).chain(then.iter().cloned()) {
        fake.update(|s| s.transfer = state);
        h.run_steps(3);
    }
}

/// Nothing went, so it isn't why the list is another one.
#[test]
fn a_review_that_was_cancelled_leaves_the_list_with_its_ticks() {
    let running = TransferState::Running {
        done: 0,
        total: 1,
        files: 1,
        current: String::new(),
        started: std::time::Instant::now(),
        left: None,
    };
    let done = TransferState::Finished(Default::default());
    for (then, waits) in [
        (vec![TransferState::Idle], true),
        (vec![running, done, TransferState::Idle], false),
    ] {
        let fake = listed(45);
        let mut h = ui_harness(fake.clone());
        click(&mut h, "docs/old-sketch.md, removed");
        click(&mut h, "Review 47 changes…");
        reviewed(&fake, &mut h, &then);
        found(&fake, &mut h, one_more);
        assert_eq!(shows(&h, "Show the new list"), waits);
        assert_eq!(shows(&h, NEW), !waits);
        if waits {
            let line = h.get_by_label("docs/old-sketch.md, removed");
            assert_eq!(line.accesskit_node().toggled(), Some(Toggled::False));
        }
    }
}

/// What was unticked was about the other one, and so is a list of what
/// differs from it.
#[test]
fn another_computer_has_a_list_of_its_own() {
    let fake = listed(0);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "docs/old-sketch.md, removed");
    let id = fake.snapshot().projects[0].id;
    let was = fake.snapshot().changes.checked[&id].clone();
    fake.update(|s| {
        let now = s.selected_peer;
        let mut others = s.peers.iter_mut();
        let other = others.find(|p| Some(p.peer.id) != now).unwrap();
        (other.online, other.peer.granted.may_push_to_me) = (true, true);
        s.selected_peer = Some(other.peer.id);
        s.changes = Default::default();
    });
    h.run_ok();
    assert!(!shows(&h, "Changed on"), "not checked yet");
    fake.update(|s| {
        s.changes.checked.insert(id, was);
    });
    found(&fake, &mut h, |l| {
        l.here.truncate(1);
        (l.there, l.both) = Default::default();
    });
    assert!(!shows(&h, "Show the new list"));
    assert!(shows(&h, "src/beds/layout.rs, changed"));
    assert!(!shows(&h, "docs/old-sketch.md"));
    std::thread::sleep(std::time::Duration::from_millis(1100));
    h.run_ok();
    let name = {
        let s = fake.snapshot();
        let peer = s.peer(s.selected_peer.unwrap()).unwrap();
        peer.peer.name.clone()
    };
    click(&mut h, &format!("Push 1 change to {name}"));
    let (req, seen) = asked(&fake);
    assert_eq!(Some(req.peer), fake.snapshot().selected_peer);
    let seen = seen.unwrap();
    assert!(names(&seen) == ["src/beds/layout.rs"] && seen.left.is_empty());
}

/// The other computer added a folder, which has no place here yet.
#[test]
fn a_file_in_a_folder_that_is_only_there_has_a_link_that_works() {
    let fake = listed(0);
    fake.update(|s| {
        s.projects[0].folders[0].local_path = None;
    });
    let mut h = ui_harness(fake.clone());
    found(&fake, &mut h, |l| {
        l.there[0].edit = Edit::Added;
        l.there[0].rel = "seeds/list.txt".into();
    });
    click(&mut h, "View seeds/list.txt");
    let Some(Action::OpenFile(ask)) = fake.actions().pop() else {
        panic!("{:?}", fake.actions())
    };
    assert_eq!(
        (&ask.rel[..], ask.copies),
        ("seeds/list.txt", Copies::There)
    );
    // A copy here can't be read, so nothing offers to show one.
    assert!(shows(&h, "src/beds/rotation.rs, new"));
    assert!(!shows(&h, "View src/beds/rotation.rs"));
    assert!(!shows(&h, "Diff src/beds/layout.rs"));
}
