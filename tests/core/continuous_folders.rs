//! Continuous pushes and pulls where whole folders go, next to what the
//! receiving computer has in them, and after a restart.

use crate::continuous_names::each_way_with;
use crate::core_support::batch::read;
use crate::core_support::continuous::*;
use crate::core_support::{start_paced, wait};
use project_transfer::core::Action;
use project_transfer::model::Direction;

const FILES: [(&str, &str); 5] = [
    ("plan.md", "plan"),
    ("trip/list.md", "list"),
    ("trip/days/one.md", "1"),
    ("trip/days/two.md", "2"),
    ("docs/deep/b.md", "b"),
];

#[test]
fn a_folder_goes_but_for_what_the_other_computer_has_of_its_own_in_it() {
    each_way_with(&FILES, |t, from, to| {
        let id = t.a.state().continuous[0].command.unwrap();
        save(&to.join("trip/own.md"), "its user's");
        // All of it at once, so that one pass finds it gone.
        std::fs::rename(from.join("trip"), from.with_file_name("moved")).unwrap();
        until("what both had to go", || {
            !to.join("trip/days").exists() && !to.join("trip/list.md").exists()
        });
        t.says(id, "Removed trip/days/ (2 files) and trip/list.md");
        t.counts(id, 3);
        assert_eq!(read(&to.join("trip/own.md")), "its user's");
        // It is that computer's change, and nothing else is.
        t.says(id, "trip/own.md changed on ");
        t.waits(id);
        assert_eq!(t.ongoing(id).left, 1);
        let said = t.printed(id);
        assert!(!said.iter().any(|l| l.contains("on both")), "{said:#?}");
        if t.ongoing(id).direction == Direction::Push {
            wait(&t.b, "B to count the same", |s| {
                s.continuous.first().is_some_and(|o| o.files == 3)
            });
        }
        // The folder is one of both again.
        save(&from.join("trip/list.md"), "once more");
        arrives(&to.join("trip/list.md"), "once more");
        assert_eq!(read(&to.join("trip/own.md")), "its user's");
    });
}

/// Someone who makes a folder is about to put something there.
#[test]
fn an_empty_folder_goes_only_where_both_had_it() {
    each_way_with(&FILES, |_, from, to| {
        std::fs::create_dir_all(to.join("fresh/inside")).unwrap();
        std::fs::remove_file(from.join("docs/deep/b.md")).unwrap();
        until("the file to go", || !to.join("docs/deep/b.md").exists());
        assert!(to.join("docs/deep").exists());
        std::fs::remove_dir_all(from.join("docs")).unwrap();
        until("the folders to go", || !to.join("docs").exists());
        save(&from.join("plan.md"), "planned");
        arrives(&to.join("plan.md"), "planned");
        assert!(to.join("fresh/inside").exists());
    });
}

/// By what is on record of both, that of the last passes included.
#[test]
fn after_a_restart_it_goes_on_from_where_it_was() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &FILES);
    let id = t.on(Direction::Push);
    save(&t.here.join("new.md"), "new");
    save(&t.here.join("plan.md"), "planned");
    arrives(&t.there.join("new.md"), "new");
    arrives(&t.there.join("plan.md"), "planned");
    t.waits(id);
    let Two {
        a,
        b,
        a_id,
        b_id,
        web,
        here,
        there,
        door,
    } = t;
    drop(a);
    // Both of their users go on meanwhile. Of more than half of the files a
    // pass would ask first.
    std::fs::remove_file(here.join("new.md")).unwrap();
    std::fs::remove_dir_all(here.join("trip/days")).unwrap();
    save(&here.join("plan.md"), "planned well");
    save(&there.join("docs/deep/b.md"), "changed there");
    let a = start_paced(da.path(), quick(), true);
    a.act(Action::AddByAddress(door.at.to_string()));
    wait(&a, "B to be back", |s| {
        s.peer(b_id).is_some_and(|p| p.online)
    });
    let t = Two {
        a,
        b,
        a_id,
        b_id,
        web,
        here,
        there,
        door,
    };
    t.run(id);
    arrives(&t.there.join("plan.md"), "planned well");
    until("what went here to go there", || {
        !t.there.join("new.md").exists() && !t.there.join("trip/days").exists()
    });
    t.says(id, "docs/deep/b.md changed on ");
    assert_eq!(read(&t.there.join("docs/deep/b.md")), "changed there");
}
