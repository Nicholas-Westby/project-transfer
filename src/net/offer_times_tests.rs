//! What Desk notes of a pull or a push by a grant: how it ended, and how
//! long it took from its own first file or folder on.

use super::*;
use crate::core::Outcome;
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
        let end = Request::EndPull { project, files };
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
        files: 1,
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
