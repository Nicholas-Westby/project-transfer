//! One transfer at a time writes into a project's folders on a computer:
//! a push from another computer, or a pull this one runs. The other one
//! is turned away before it writes anything, and told which is under way.

mod support;

use project_transfer::model::{Direction, ProjectId};
use project_transfer::transfer::{self, Preview};
use std::path::Path;
use std::time::Duration;
use support::delay::{Link, open_through};
use support::*;
use tokio::sync::mpsc;

/// Long enough for the slow transfer to still be writing while the other
/// one is asked for over a direct connection.
const ONE_WAY: Duration = Duration::from_millis(200);

fn fill(root: &Path) {
    for i in 0..30 {
        write(root, &format!("beds/bed{i}.txt"), "seedlings");
    }
}

async fn name(i: &Instance) -> String {
    i.shared.settings.read().await.name.clone()
}

/// The preview of `d` of `project` from `a` to or from `b`, over `conn`.
async fn preview(
    conn: &mut project_transfer::net::Connection,
    a: &Instance,
    b: &Instance,
    project: ProjectId,
    d: Direction,
) -> Preview {
    let req = a.request(b, project, d).await;
    transfer::prepare(conn, &a.shared, req).await.unwrap()
}

/// `a`'s transfer over a direct connection, and why it failed.
async fn refused(a: &Instance, b: &Instance, project: ProjectId, d: Direction) -> String {
    let mut conn = a.open(b).await;
    let preview = preview(&mut conn, a, b, project, d).await;
    let (tx, _rx) = mpsc::unbounded_channel();
    let ran = transfer::execute(&mut conn, &a.shared, preview, tx, Default::default()).await;
    format!(
        "{:#}",
        ran.expect_err("both transfers wrote into the project")
    )
}

#[tokio::test]
async fn a_push_into_a_project_this_computer_is_pulling_is_turned_away() {
    let (a, b) = pair_full().await;
    let theirs = b.project_dir("garden");
    fill(&theirs);
    let p = b.add_project("Garden", &[("app", &theirs)]).await;
    let (a_name, b_name) = (name(&a).await, name(&b).await);

    let link = Link::start(b.addr, ONE_WAY).await;
    let mut conn = open_through(&a, &b, &link).await;
    let slow = preview(&mut conn, &a, &b, p.id, Direction::Pull).await;
    let (tx, _rx) = mpsc::unbounded_channel();
    let pulling = transfer::execute(&mut conn, &a.shared, slow, tx, Default::default());
    let pushing = async {
        wait_for(|| a.shared.writers.of(p.id).is_some()).await;
        refused(&b, &a, p.id, Direction::Push).await
    };
    let (pulled, why) = tokio::join!(pulling, pushing);
    let want = format!(
        "{a_name} is pulling `Garden` from {b_name} right now, so nothing was pushed. Push \
         again once that is done."
    );
    assert!(why.contains(&want), "{why}");
    assert_eq!(pulled.unwrap().files, 30, "the pull went on");
    let at = path_of(&a, p.id, p.folders[0].id).await.unwrap();
    assert_eq!(tree(&at), tree(&theirs));

    // Done, the pull lets the project go.
    assert_eq!(a.shared.writers.of(p.id), None);
    push(&b, &a, p.id, false).await;
}

#[tokio::test]
async fn a_pull_of_a_project_another_computer_is_pushing_here_is_turned_away() {
    let (a, b) = pair_full().await;
    let mine = a.project_dir("garden");
    fill(&mine);
    let p = a.add_project("Garden", &[("app", &mine)]).await;
    let a_name = name(&a).await;

    let link = Link::start(b.addr, ONE_WAY).await;
    let mut conn = open_through(&a, &b, &link).await;
    let slow = preview(&mut conn, &a, &b, p.id, Direction::Push).await;
    let (tx, _rx) = mpsc::unbounded_channel();
    let pushing = transfer::execute(&mut conn, &a.shared, slow, tx, Default::default());
    let pulling = async {
        wait_for(|| b.shared.writers.of(p.id).is_some()).await;
        refused(&b, &a, p.id, Direction::Pull).await
    };
    let (pushed, why) = tokio::join!(pushing, pulling);
    let want = format!(
        "{a_name} is pushing `Garden` to this computer right now, so nothing was pulled. \
         Pull again once that is done."
    );
    assert!(why.contains(&want), "{why}");
    assert_eq!(pushed.unwrap().files, 30, "the push went on");

    // The push's end lets the project go.
    wait_for(|| b.shared.writers.of(p.id).is_none()).await;
    pull(&b, &a, p.id).await;
}

#[tokio::test]
async fn a_computer_that_goes_away_while_pushing_lets_the_project_go() {
    let (a, b) = pair_full().await;
    let mine = a.project_dir("garden");
    fill(&mine);
    let p = a.add_project("Garden", &[("app", &mine)]).await;

    let link = Link::start(b.addr, ONE_WAY).await;
    let mut conn = open_through(&a, &b, &link).await;
    let slow = preview(&mut conn, &a, &b, p.id, Direction::Push).await;
    let (tx, _rx) = mpsc::unbounded_channel();
    let pushing = transfer::execute(&mut conn, &a.shared, slow, tx, Default::default());
    tokio::select! {
        _ = pushing => panic!("the push ended before its computer went away"),
        _ = wait_for(|| b.shared.writers.of(p.id).is_some()) => {}
    }
    // Gone without a word, as a computer put to sleep or unplugged would.
    drop(conn);
    wait_for(|| b.shared.writers.of(p.id).is_none()).await;
    pull(&b, &a, p.id).await;
}
