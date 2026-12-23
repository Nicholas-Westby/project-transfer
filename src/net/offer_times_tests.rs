//! How long a pull took, as Desk notes it: from its own first file on.

use super::*;
use std::time::{Duration, Instant};

impl Desk {
    /// Reads the one file of a folder.
    async fn read(&mut self, project: Uuid, folder: Uuid) {
        let Response::FileHeader { size, .. } = self.ask(file(project, folder)).await else {
            panic!("expected the file");
        };
        self.bytes(size).await;
    }

    /// Ends a pull, and gives how long Desk says it took.
    async fn noted(&mut self, project: Uuid, files: u64) -> Option<Duration> {
        let end = Request::EndPull { project, files };
        assert_eq!(self.ask(end).await, Response::Ok);
        loop {
            if let NetEvent::UsedGrant { took, .. } = self.events.recv().await.unwrap() {
                return took;
            }
        }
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
    let took = d.noted(TIDES, 1).await.expect("a time");
    let all = began.elapsed();
    assert!(took <= all, "{took:?} of {all:?}");
}

#[tokio::test]
async fn a_pull_that_reads_no_file_does_not_take_the_time_of_the_one_before() {
    let mut d = one_never_ended().await;
    assert_eq!(d.noted(TIDES, 0).await, None);
}
