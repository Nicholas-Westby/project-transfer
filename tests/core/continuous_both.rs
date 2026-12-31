//! One project pushed and pulled at once, for two copies that somebody works
//! in on each computer.

use crate::core_support::continuous::*;
use crate::core_support::kept::keep;
use crate::core_support::wait;
use project_transfer::core::Action;
use project_transfer::model::Direction;

#[test]
fn one_file_goes_to_and_fro_as_each_of_them_saves_it() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(
        da.path(),
        db.path(),
        &[("plan.md", "one"), ("ours.md", "x")],
    );
    let both = [t.on(Direction::Pull), t.on(Direction::Push)];
    for n in 0..5 {
        save(&t.here.join("plan.md"), &format!("{n} from here"));
        arrives(&t.there.join("plan.md"), &format!("{n} from here"));
        save(&t.there.join("plan.md"), &format!("{n} from there"));
        arrives(&t.here.join("plan.md"), &format!("{n} from there"));
        // Another one on each side at the same time.
        save(&t.here.join("ours.md"), &format!("ours {n}"));
        save(&t.there.join("theirs.md"), &format!("theirs {n}"));
        arrives(&t.there.join("ours.md"), &format!("ours {n}"));
        arrives(&t.here.join("theirs.md"), &format!("theirs {n}"));
    }
    for id in both {
        wait(&t.a, "all of them to be counted", |s| {
            let on = s.ongoing(id);
            on.is_some_and(|o| (o.files, o.left, o.stuck) == (10, 0, 0))
        });
        let said = t.printed(id);
        assert!(!said.iter().any(|l| l.contains("stay")), "{said:#?}");
    }
}

#[test]
fn what_the_other_one_brings_over_is_not_left_alone() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = two(da.path(), db.path(), &[("a/plan.md", "one"), ("b.md", "b")]);
    let pull = t.on(Direction::Pull);
    let push = t.on(Direction::Push);
    // It can't come just yet, so the push finds it there.
    let kept = keep(&t.here.join("a/plan.md"));
    save(&t.there.join("a/plan.md"), "two, there");
    t.says(pull, "Couldn't pull a/plan.md: ");
    save(&t.here.join("b.md"), "bb");
    wait(&t.a, "the other file to go", |s| {
        s.ongoing(push).is_some_and(|o| o.files == 1)
    });
    assert_eq!(t.ongoing(push).left, 0);
    assert_eq!(t.printed(push), [t.nothing_yet(), "Pushed b.md.".into()]);
    drop(kept);
    arrives(&t.here.join("a/plan.md"), "two, there");

    // With the pull off nothing takes it over, which its user has to know.
    t.a.act(Action::StopCommand(pull));
    t.over(pull);
    save(&t.there.join("a/plan.md"), "three, there");
    save(&t.here.join("b.md"), "bbb");
    let name = t.b_name();
    t.says(push, &format!("a/plan.md changed on {name}, so it stays"));
    wait(&t.a, "it to be counted", |s| {
        s.ongoing(push).is_some_and(|o| o.left == 1)
    });
    let said = t.printed(push);
    let told = said.iter().filter(|l| l.contains("so it stays")).count();
    assert_eq!(told, 1, "{said:#?}");
}
