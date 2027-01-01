//! What Desk notes of a pull or a push by a grant: how it ended, and how
//! long it took from its own first file or folder on.

use super::*;
use crate::core::Outcome;
use crate::model::Direction;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

type Use = (Uuid, Outcome, Option<Duration>);

impl Desk {
    /// Reads the one file of a folder.
    async fn read(&mut self, project: Uuid, folder: Uuid) {
        let Response::FileHeader { size, .. } = self.ask(file(project, folder)).await else {
            panic!("expected the file");
        };
        self.bytes(size).await;
    }

    async fn end_pull(&mut self, project: Uuid, files: u64) {
        let end = Request::EndPull {
            project,
            files,
            removed: None,
            failed: None,
            pass: None,
        };
        assert_eq!(self.ask(end).await, Response::Ok);
    }

    /// Hangs up, and gives all that Desk noted.
    async fn noted(mut self) -> Vec<Use> {
        self.to.shutdown().await.unwrap();
        // Desk hangs up too once it is done with the connection.
        self.to.read_to_end(&mut vec![]).await.unwrap();
        let mut all = vec![];
        while let Ok(event) = self.events.try_recv() {
            if let NetEvent::UsedGrant {
                project,
                outcome,
                took,
                ..
            } = event
            {
                all.push((project, outcome, took));
            }
        }
        all
    }
}

/// Two projects are pulled over one connection, and Desk's user unticks
/// the first while it is read: Desk refuses its end.
async fn one_never_ended() -> Desk {
    let mut d = desk(Permissions::default()).await;
    let grant = remote_commands::pull_files(&[d.sandbox], 6);
    d.s.projects.write().await[1].commands.push(grant);
    d.read(GARDEN, APP).await;
    d.s.projects.write().await[0].commands.clear();
    let end = Request::EndPull {
        project: GARDEN,
        removed: None,
        failed: None,
        files: 1,
        pass: None,
    };
    d.refused(end).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    d
}

#[tokio::test]
async fn a_pull_after_one_that_never_ended_is_timed_by_itself() {
    let mut d = one_never_ended().await;
    let began = Instant::now();
    d.read(TIDES, SRC).await;
    d.end_pull(TIDES, 1).await;
    let all = began.elapsed();
    let noted = d.noted().await;
    let [
        (GARDEN, Outcome::Stopped, Some(_)),
        (TIDES, Outcome::Completed, Some(took)),
    ] = noted[..]
    else {
        panic!("{noted:?}");
    };
    assert!(took <= all, "{took:?} of {all:?}");
}

#[tokio::test]
async fn a_pull_that_reads_no_file_does_not_take_the_time_of_the_one_before() {
    let mut d = one_never_ended().await;
    d.end_pull(TIDES, 0).await;
    let noted = d.noted().await;
    let ends = [(GARDEN, Outcome::Stopped), (TIDES, Outcome::Completed)];
    assert_eq!(noted.iter().map(|n| (n.0, n.1)).collect::<Vec<_>>(), ends);
    assert_eq!(noted[1].2, None);
}

/// The other computer's user cancels it, or the network goes: nothing
/// says that it ends.
#[tokio::test]
async fn a_pull_that_breaks_off_is_noted_too() {
    let mut d = desk(Permissions::default()).await;
    d.read(GARDEN, APP).await;
    let noted = d.noted().await;
    let stopped = matches!(noted[..], [(GARDEN, Outcome::Stopped, Some(_))]);
    assert!(stopped, "{noted:?}");
}

#[tokio::test]
async fn a_push_that_breaks_off_is_noted_too() {
    let mut d = desk(Permissions::default()).await;
    let garden = {
        let mut all = d.s.projects.write().await;
        all[0].commands = vec![remote_commands::push_files(&[d.sandbox], 9)];
        crate::transfer::projects::wire_project(&all[0])
    };
    let begin = Request::BeginPush {
        project: garden,
        folder: APP,
        expected_path: d.dir.path().join("app").display().to_string(),
        home_hints: Default::default(),
        only: false,
        pass: None,
        bound: false,
        own_times: false,
    };
    assert_eq!(d.ask(begin).await, Response::Ok);
    let noted = d.noted().await;
    let stopped = matches!(noted[..], [(GARDEN, Outcome::Stopped, Some(_))]);
    assert!(stopped, "{noted:?}");
}

/// One that may pull anything goes by no command, so no command's history
/// tells of it.
#[tokio::test]
async fn a_computer_that_may_pull_anyway_uses_no_grant() {
    let mut d = desk(Permissions {
        may_pull_from_me: true,
        ..Permissions::default()
    })
    .await;
    d.read(GARDEN, APP).await;
    d.end_pull(GARDEN, 1).await;
    d.read(TIDES, SRC).await;
    assert_eq!(d.noted().await, []);
}

const ON: Uuid = Uuid::from_u128(77);

impl Desk {
    /// The look that a pass begins with.
    async fn looks(&mut self, project: Uuid, folder: Uuid) {
        let mut look = scan(project, folder, None);
        if let Request::Manifest { pass, .. } = &mut look {
            *pass = Some(ON);
        }
        assert!(matches!(self.ask(look).await, Response::Manifest(_)));
    }
}

/// Whether the continuous pull of garden is over, by an answer to it.
async fn over(d: &mut Desk) -> bool {
    let ask = Request::Continuous {
        id: ON,
        project: GARDEN,
        direction: Direction::Pull,
        seen: 0,
        ignore: None,
        wait: 0,
    };
    match d.ask(ask).await {
        Response::Continuous { stopped, .. } => stopped,
        other => panic!("{other:?}"),
    }
}

/// The bar on Desk adds up what the passes brought.
#[tokio::test]
async fn a_pass_brings_no_more_than_it_asked_for_and_only_of_its_project() {
    let mut d = desk(Permissions::default()).await;
    let grant = remote_commands::pull_files(&[d.sandbox], 6);
    d.s.projects.write().await[1].commands.push(grant);
    assert!(!over(&mut d).await);
    for (project, folder) in [(GARDEN, APP), (TIDES, SRC)] {
        d.looks(project, folder).await;
        d.read(project, folder).await;
        let end = Request::EndPull {
            project,
            files: u64::MAX,
            removed: None,
            failed: None,
            pass: Some(ON),
        };
        assert_eq!(d.ask(end).await, Response::Ok);
    }
    let mut sent = vec![];
    while let Ok(event) = d.events.try_recv() {
        if let NetEvent::Sent {
            project,
            files,
            pass,
        } = event
        {
            sent.push((project, files, pass.map(|p| p.id)));
        }
    }
    assert_eq!(sent, [(GARDEN, 1, Some(ON)), (TIDES, u64::MAX, None)]);
}

/// Such as that of a chain's step. Nothing of it counts to the passes.
#[tokio::test]
async fn another_pull_while_one_is_on_is_a_use_by_itself() {
    let mut d = desk(Permissions::default()).await;
    assert!(!over(&mut d).await);
    assert!(matches!(
        d.ask(scan(GARDEN, APP, None)).await,
        Response::Manifest(_)
    ));
    d.read(GARDEN, APP).await;
    let came = d.s.continuous.pull(d.sandbox, GARDEN, Some(ON)).unwrap();
    assert_eq!(came.take().files, 0);
    d.end_pull(GARDEN, 1).await;
    let noted = d.noted().await;
    let ends: Vec<_> = noted.iter().map(|n| (n.0, n.1)).collect();
    assert!(ends.contains(&(GARDEN, Outcome::Completed)), "{noted:?}");
}

/// It asks before each pass and all the while in between, and once more
/// before it hears that Desk's user stopped it.
#[tokio::test]
async fn a_continuous_pull_is_one_use_until_it_ends() {
    let mut d = desk(Permissions::default()).await;
    for _ in 0..3 {
        assert!(!over(&mut d).await);
    }
    d.s.continuous.stop(ON, &d.s.events);
    assert!(over(&mut d).await);
    let noted = d.noted().await;
    let noted: Vec<_> = noted.iter().map(|(p, how, _)| (*p, *how)).collect();
    assert_eq!(noted, [(GARDEN, Outcome::Stopped)]);
}
