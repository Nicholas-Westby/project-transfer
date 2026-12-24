//! Batches between two app cores on 127.0.0.1, driven through actions as
//! the window would: several projects compared over one connection and
//! run after one confirmation.

mod chain_support;
mod core_support;
mod remote_support;

use core_support::batch::*;
use core_support::wait;
use project_transfer::core::{Action, ItemState, TransferState};
use project_transfer::model::{Direction, TransferKind};

#[test]
fn one_batch_fills_a_computer_that_has_no_projects() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let web = project(&a, da.path(), "web", &[("index.html", "<p>hi</p>")]);
    let api = project(&a, da.path(), "api", &[("src/main.rs", "fn main() {}")]);
    let docs = project(&a, da.path(), "docs", &[("guide.md", "# Guide")]);

    ask(&a, &b, TransferKind::Push, vec![web, api, docs]);
    let ready = compared(&a);
    let names: Vec<&str> = ready.items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["web", "api", "docs"]);
    for item in &ready.items {
        let p = item.preview.as_deref().expect("compared");
        assert_eq!(item.state, ItemState::Ready, "{}", item.name);
        let c = p.counts();
        let src = u64::from(item.name == "api");
        assert_eq!((c.added, c.folders), (1, src), "{}", item.name);
    }
    a.act(Action::Execute);
    let done = finished(&a);
    for item in &done.items {
        assert!(matches!(item.state, ItemState::Done(_)), "{item:?}");
    }
    let dev = db.path().join("Dev");
    assert_eq!(read(&dev.join("web/index.html")), "<p>hi</p>");
    assert_eq!(read(&dev.join("api/src/main.rs")), "fn main() {}");
    assert_eq!(read(&dev.join("docs/guide.md")), "# Guide");
    wait(&b, "B to take in all three", |s| s.projects.len() == 3);
    let lines: Vec<String> = a.state().activity.iter().map(|l| l.text.clone()).collect();
    for name in ["web", "api", "docs"] {
        let line = format!("{name}: Pushed ");
        assert!(lines.iter().any(|l| l.starts_with(&line)), "{lines:#?}");
    }

    a.act(Action::DismissTransfer);
    a.settle();
    assert_eq!(a.state().transfer, TransferState::Idle);
    // Again, nothing is left to do, and nothing runs.
    ask(&a, &b, TransferKind::Push, vec![web, api, docs]);
    let again = compared(&a);
    assert!(again.nothing_to_do(), "{again:?}");
}

#[test]
fn one_batch_pulls_the_projects_only_the_other_computer_has() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let seeds = project(&b, db.path(), "seeds", &[("list.csv", "tomato")]);
    let tides = project(&b, db.path(), "tides", &[("march.txt", "high at 6")]);
    let b_id = b.state().me.id;
    a.act(Action::SelectPeer(b_id));
    wait(&a, "B's projects", |s| {
        s.remote_projects.contains_key(&seeds) && s.remote_projects.contains_key(&tides)
    });

    ask(&a, &b, TransferKind::Pull, vec![seeds, tides]);
    let ready = compared(&a);
    assert_eq!(
        ready.items[1].name, "tides",
        "named as the other computer has it"
    );
    a.act(Action::Execute);
    finished(&a);
    let dev = da.path().join("Dev");
    assert_eq!(read(&dev.join("seeds/list.csv")), "tomato");
    assert_eq!(read(&dev.join("tides/march.txt")), "high at 6");
    let s = a.state();
    assert!(s.project(seeds).is_some() && s.project(tides).is_some());
}

#[test]
fn two_new_projects_bound_for_one_folder_are_not_run_together() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    // Two folders named app: here each would land in Dev/app.
    let shop = project(&b, &db.path().join("shop"), "app", &[("shop.txt", "shop")]);
    let blog = project(&b, &db.path().join("blog"), "app", &[("blog.txt", "blog")]);

    ask(&a, &b, TransferKind::Pull, vec![shop, blog]);
    let ready = compared(&a);
    assert_eq!(ready.items[0].state, ItemState::Ready);
    match &ready.items[1].state {
        ItemState::LeftOut(why) => assert!(why.contains("where app goes too"), "{why}"),
        other => panic!("the second should be left out, not {other:?}"),
    }
    a.act(Action::Execute);
    finished(&a);
    let dev = da.path().join("Dev");
    assert_eq!(read(&dev.join("app/shop.txt")), "shop");
    assert!(!dev.join("app/blog.txt").exists());

    // On its own afterwards, it finds a folder of its own.
    a.act(Action::DismissTransfer);
    ask(&a, &b, TransferKind::Pull, vec![blog]);
    compared(&a);
    a.act(Action::Execute);
    finished(&a);
    assert_eq!(read(&dev.join("app 2/blog.txt")), "blog");
}

#[test]
fn a_synced_batch_takes_each_project_its_own_way() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let mine = project(&a, da.path(), "mine", &[("a.txt", "from A")]);
    let theirs = project(&b, db.path(), "theirs", &[("b.txt", "from B")]);

    ask(&a, &b, TransferKind::Sync, vec![mine, theirs]);
    let ready = compared(&a);
    let way = |i: usize| ready.items[i].preview.as_ref().unwrap().request.direction;
    assert_eq!((way(0), way(1)), (Direction::Push, Direction::Pull));
    a.act(Action::Execute);
    finished(&a);
    assert_eq!(read(&db.path().join("Dev/mine/a.txt")), "from A");
    assert_eq!(read(&da.path().join("Dev/theirs/b.txt")), "from B");
}

#[test]
fn a_project_the_other_computer_refuses_leaves_the_rest_to_run() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let first = project(&a, da.path(), "first", &[("1.txt", "1")]);
    let second = project(&a, da.path(), "second", &[("2.txt", "2")]);
    ask(&a, &b, TransferKind::Push, vec![first, second]);
    compared(&a);
    // After the preview, a file takes the place of first's folder on B.
    let dev = db.path().join("Dev");
    std::fs::create_dir_all(&dev).unwrap();
    std::fs::write(dev.join("first"), "in the way").unwrap();
    a.act(Action::Execute);
    let done = finished(&a);
    match &done.items[0].state {
        ItemState::Failed(why) => assert!(why.contains("Could not create"), "{why}"),
        other => panic!("first should have failed, not {other:?}"),
    }
    assert!(
        matches!(done.items[1].state, ItemState::Done(_)),
        "{done:?}"
    );
    assert_eq!(read(&dev.join("second/2.txt")), "2");
}

#[test]
fn a_lost_connection_stops_the_batch_and_says_what_did_not_start() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let first = project(&a, da.path(), "first", &[("1.txt", "1")]);
    let second = project(&a, da.path(), "second", &[("2.txt", "2")]);
    ask(&a, &b, TransferKind::Push, vec![first, second]);
    compared(&a);
    // B quits after the preview, taking the connection with it.
    let b_name = b.state().me.name.clone();
    drop(b);
    a.act(Action::Execute);
    let done = finished(&a);
    let ItemState::Failed(why) = &done.items[0].state else {
        panic!("{:?}", done.items[0]);
    };
    let place = format!("This happened in the connection to {b_name}.");
    assert!(why.ends_with(&place), "{why}");
    assert_eq!(done.items[1].state, ItemState::NotStarted);
    assert!(done.stopped());
    assert!(!db.path().join("Dev/second").exists());
    let s = a.state();
    let last = &s.activity.last().unwrap().text;
    assert!(last.contains("so second didn't start"), "{last}");
}

#[test]
fn cancelling_a_comparison_closes_the_batch_for_good() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let one = project(&a, da.path(), "one", &[("1.txt", "1")]);
    let two = project(&a, da.path(), "two", &[("2.txt", "2")]);
    ask(&a, &b, TransferKind::Push, vec![one, two]);
    a.act(Action::CancelTransfer);
    a.settle();
    assert_eq!(a.state().transfer, TransferState::Idle);
    // Comparing went on in the background; what it found is dropped.
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(a.state().transfer, TransferState::Idle);
    a.act(Action::Execute);
    a.settle();
    assert_eq!(a.state().transfer, TransferState::Idle);
    assert!(!db.path().join("Dev/one").exists());
}

#[test]
fn a_project_with_every_line_unticked_is_left_out_when_the_batch_runs() {
    let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = paired(da.path(), db.path());
    let web = project(&a, da.path(), "web", &[("index.html", "<p>hi</p>")]);
    let docs = project(
        &a,
        da.path(),
        "docs",
        &[("guide.md", "# Guide"), ("draft.md", "…")],
    );

    ask(&a, &b, TransferKind::Push, vec![web, docs]);
    let ready = compared(&a);
    let item = |id| ready.items.iter().find(|i| i.project == id).unwrap();
    let untick = |project, rel: &str| Action::Tick {
        project,
        folder: item(project).preview.as_ref().unwrap().folders[0].folder,
        rel: rel.into(),
        ticked: false,
    };
    a.act(untick(web, "index.html"));
    a.act(untick(docs, "draft.md"));
    a.settle();
    let shown = batch(&a);
    let web_preview = shown.items[0].preview.as_ref().unwrap();
    assert!(web_preview.all_unticked(), "the window sees it at once");

    a.act(Action::Execute);
    let done = finished(&a);
    let why = "Every line was unticked, so it was left as it is.";
    assert_eq!(done.items[0].state, ItemState::LeftOut(why.into()));
    assert!(
        matches!(done.items[1].state, ItemState::Done(_)),
        "{done:?}"
    );
    let dev = db.path().join("Dev");
    assert!(!dev.join("web").exists());
    assert_eq!(read(&dev.join("docs/guide.md")), "# Guide");
    assert!(!dev.join("docs/draft.md").exists());
    let lines: Vec<String> = a.state().activity.iter().map(|l| l.text.clone()).collect();
    let left = "Left 1 unticked file as it was.";
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("docs: Pushed ") && l.contains(left)),
        "{lines:#?}"
    );
}

/// Pull files stands in for leave to pull, project by project: a
/// computer that may neither push nor pull still gets both of these.
#[test]
fn a_batch_pulls_the_projects_another_computer_lets_it_through_pull_files() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = remote_support::paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden", &[("plan.txt", "beds")]);
    let tides = project(&pair.host, dh.path(), "tides", &[("high.txt", "06:12")]);
    let hidden = project(&pair.host, dh.path(), "hidden", &[("key.txt", "s3cret")]);
    for id in [garden, tides] {
        let who = vec![pair.sandbox_id];
        pair.host.act(Action::LetPullFiles(id, who));
    }
    pair.host.settle();

    ask(
        &pair.sandbox,
        &pair.host,
        TransferKind::Pull,
        vec![garden, tides, hidden],
    );
    let ready = compared(&pair.sandbox);
    let states: Vec<bool> = ready.items.iter().map(|i| i.preview.is_some()).collect();
    assert_eq!(states, [true, true, false], "{:#?}", ready.items);
    pair.sandbox.act(Action::Execute);
    finished(&pair.sandbox);
    let dev = ds.path().join("Dev");
    assert_eq!(read(&dev.join("garden/plan.txt")), "beds");
    assert_eq!(read(&dev.join("tides/high.txt")), "06:12");
    assert!(!dev.join("hidden").exists());
}
