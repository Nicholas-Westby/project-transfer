//! What the computer shows that didn't start a continuous push or pull: the
//! list on the project's page is right after each pass, without a check.

use crate::core_support::continuous::*;
use crate::core_support::kept::keep;
use crate::core_support::wait;
use project_transfer::core::{Action, Checked};
use project_transfer::model::Direction;
use project_transfer::transfer::check::Found;

/// Has B look at both copies, until it shows what `waits` is after.
fn checked(t: &Two, waits: impl Fn(&Checked) -> bool) -> Checked {
    t.b.act(Action::SelectPeer(t.a_id));
    t.b.act(Action::Star(t.web, true));
    t.b.act(Action::CheckChanges(Some(t.web)));
    rest(t);
    shows(t, waits)
}

/// Until B made every check it was asked for. Each of the actions above asks
/// for one, so what the first found can be looked at again by the next.
fn rest(t: &Two) {
    let watch = t.b.state().me.watch.clone();
    // The time of the next round goes with the interval, and the new one
    // shows once nothing is left to check.
    t.b.act(Action::SetWatch {
        on: true,
        every_min: watch.every_min + 1,
        shown_group: watch.shown_group,
    });
    t.b.settle();
    wait(&t.b, "B's checks to come to rest", |s| {
        s.changes.next_ms.is_some()
    });
}

fn shows(t: &Two, waits: impl Fn(&Checked) -> bool) -> Checked {
    wait(&t.b, "B's list to be right", |s| {
        s.changes.checking.is_none() && s.changes.checked.get(&t.web).is_some_and(&waits)
    });
    t.b.state().changes.checked[&t.web].clone()
}

fn same(c: &Checked) -> bool {
    c.found == Ok(Found::Same)
}

#[test]
fn what_a_push_brings_is_off_the_receiving_computers_list_at_once() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let files = [("plan.md", "1"), ("old/a.md", "a"), ("theirs.md", "t")];
    let t = two_open(da.path(), db.path(), &files);
    save(&t.here.join("plan.md"), "two");
    save(&t.here.join("new.md"), "new");
    std::fs::remove_dir_all(t.here.join("old")).unwrap();
    let before = checked(&t, |c| c.list.there.len() == 3);
    t.on(Direction::Push);
    let after = shows(&t, same);
    assert_eq!(after.at_ms, before.at_ms, "nothing was looked at again");

    // What it changed itself stays on its list.
    save(&t.there.join("theirs.md"), "changed there");
    let before = checked(&t, |c| c.list.here.len() == 1);
    save(&t.here.join("plan.md"), "three");
    arrives(&t.there.join("plan.md"), "three");
    // A moment later than the file, which a check can have listed by then.
    wait(&t.b, "the pass to be counted", |s| {
        s.continuous.first().is_some_and(|o| o.passes >= 2)
    });
    shows(&t, |c| c.list == before.list);
}

#[test]
fn what_a_pull_takes_is_off_the_list_of_the_computer_it_comes_from() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two_open(da.path(), db.path(), &[("a/plan.md", "one"), ("b.md", "b")]);
    save(&t.there.join("a/plan.md"), "two");
    let before = checked(&t, |c| c.list.here.len() == 1);
    t.on(Direction::Pull);
    let after = shows(&t, same);
    assert_eq!(after.at_ms, before.at_ms, "nothing was looked at again");

    // One that was read there and couldn't be written here stays on it.
    let kept = keep(&t.here.join("a/plan.md"));
    save(&t.there.join("a/plan.md"), "three");
    save(&t.there.join("b.md"), "bb");
    arrives(&t.here.join("b.md"), "bb");
    // It is tried again and again from here on, which stops no check.
    wait(&t.b, "the pass to be counted", |s| {
        s.continuous.first().is_some_and(|o| o.passes >= 2)
    });
    t.b.act(Action::CheckChanges(Some(t.web)));
    let plan = |c: &Checked| c.list.here.iter().any(|l| l.rel == "a/plan.md");
    shows(&t, plan);
    save(&t.there.join("b.md"), "bbb");
    arrives(&t.here.join("b.md"), "bbb");
    wait(&t.b, "the pass to be counted", |s| {
        s.continuous.first().is_some_and(|o| o.passes >= 3)
    });
    shows(&t, plan);
    drop(kept);
    arrives(&t.here.join("a/plan.md"), "three");
}
