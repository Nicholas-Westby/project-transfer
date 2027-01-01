//! A transfer whose other computer stops answering in the middle of it, with
//! the connection open, as one that is put to sleep: Stop ends it all the
//! same.

use crate::support::delay::{Link, open_through};
use crate::support::*;
use project_transfer::model::Direction;
use project_transfer::transfer::{self, Cancelled, Progress};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

/// More than what fits in the buffers on the way.
const BIG: usize = 200 * 1024 * 1024;

async fn stops(direction: Direction) {
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "a.txt", "small");
    let p = a.add_project("Garden", &[("app", &src)]).await;
    push(&a, &b, p.id, false).await;
    let there = b.dev().join("app");
    let from = match direction {
        Direction::Push => &src,
        Direction::Pull => &there,
    };
    write(from, "a.txt", "small, and changed");
    std::fs::write(from.join("big.bin"), vec![7u8; BIG]).unwrap();

    let link = Link::start(b.addr, Duration::ZERO).await;
    let mut conn = open_through(&a, &b, &link).await;
    let req = a.request(&b, p.id, direction).await;
    let preview = transfer::prepare(&mut conn, &a.shared, req).await.unwrap();
    let (tx, mut rx) = unbounded_channel();
    let stop = CancellationToken::new();
    let run = transfer::execute(&mut conn, &a.shared, preview, tx, stop.clone());
    let hang = async {
        while let Some(progress) = rx.recv().await {
            if matches!(progress, Progress::File { bytes_done, .. } if bytes_done > 1024 * 1024) {
                break;
            }
        }
        link.hang();
        // Until all that fits on the way is there and it waits for good.
        tokio::time::sleep(Duration::from_millis(500)).await;
        stop.cancel();
        Instant::now()
    };
    let both = async { tokio::join!(run, hang) };
    let (ran, stopped) = tokio::time::timeout(Duration::from_secs(60), both)
        .await
        .expect("it goes on after Stop");
    assert!(ran.unwrap_err().is::<Cancelled>());
    let took = stopped.elapsed();
    assert!(took < Duration::from_secs(5), "it took {took:?}");
    assert!(temps(&src).is_empty());

    // The next one goes on where it stood: the file that arrived is no
    // change of the computer that has it now.
    write(from, "a.txt", "small, and changed again");
    std::fs::write(from.join("big.bin"), "less").unwrap();
    let mut conn = a.open(&b).await;
    let req = a.request(&b, p.id, direction).await;
    let preview = transfer::prepare(&mut conn, &a.shared, req).await.unwrap();
    let f = &preview.folders[0];
    assert_eq!(f.plan.changes.len(), 2, "{:?}", f.plan.changes);
    assert!(f.unproven.is_empty(), "{:?}", f.unproven);
    assert!(f.unticked.is_empty(), "{:?}", f.unticked);
}

/// Keeps a file where it is for as long as this is held.
#[cfg(windows)]
struct Holds(#[expect(dead_code, reason = "it is only held")] std::fs::File);

#[cfg(windows)]
impl Holds {
    fn on_to(file: PathBuf) -> Holds {
        use std::os::windows::fs::OpenOptionsExt;
        let mut alone = std::fs::File::options();
        // Others may read it and no more.
        Holds(alone.read(true).share_mode(1).open(file).unwrap())
    }
}

#[cfg(unix)]
struct Holds(PathBuf);

#[cfg(unix)]
impl Holds {
    fn on_to(file: PathBuf) -> Holds {
        let holds = Holds(file.parent().unwrap().to_owned());
        holds.allow(0o555);
        holds
    }

    fn allow(&self, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(&self.0, mode).unwrap();
    }
}

#[cfg(unix)]
impl Drop for Holds {
    fn drop(&mut self) {
        self.allow(0o755);
    }
}

/// A folder is removed by mistake, and a push of that is stopped before the
/// other computer said what came of it. Once it is back here, what is gone
/// there is this computer's own and nothing that the other one removed.
/// With `in_part` that computer couldn't remove all of it.
async fn comes_back_as_a_new_one(in_part: bool) {
    const FILES: u64 = 300;
    let (a, b) = pair_full().await;
    let src = a.project_dir("app");
    write(&src, "a.txt", "a");
    for n in 1..FILES {
        write(&src, &format!("old/{n}.txt"), &format!("{n}"));
    }
    write(&src, "old/z/open.txt", "0");
    let p = a.add_project("Garden", &[("app", &src)]).await;
    push(&a, &b, p.id, false).await;
    let (old, there) = (src.join("old"), b.dev().join("app/old"));
    let bin = a.root().join("recycle bin");
    std::fs::rename(&old, &bin).unwrap();
    let holds = in_part.then(|| Holds::on_to(there.join("z/open.txt")));

    let link = Link::start(b.addr, Duration::ZERO).await;
    let mut conn = open_through(&a, &b, &link).await;
    let req = a.request(&b, p.id, Direction::Push).await;
    let preview = transfer::prepare(&mut conn, &a.shared, req).await.unwrap();
    let (tx, mut rx) = unbounded_channel();
    let stop = CancellationToken::new();
    let run = transfer::execute(&mut conn, &a.shared, preview, tx, stop.clone());
    let goes = async {
        while let Some(progress) = rx.recv().await {
            if matches!(&progress, Progress::File { rel, .. } if rel == "old") {
                break;
            }
        }
        if in_part {
            // Its answer is on its way as the transfer is stopped.
            link.answers_late(Duration::from_millis(150));
            wait_for(|| files(&there) < FILES).await;
        } else {
            link.mute();
            wait_for(|| !there.exists()).await;
        }
        stop.cancel();
    };
    let (ran, ()) = tokio::join!(run, goes);
    assert!(ran.unwrap_err().is::<Cancelled>());

    std::fs::rename(&bin, &old).unwrap();
    for (from, to, direction) in [(&a, &b, Direction::Push), (&b, &a, Direction::Pull)] {
        let mut conn = from.open(to).await;
        let req = from.request(to, p.id, direction).await;
        let sync = transfer::prepare_sync(&mut conn, &from.shared, req).await;
        let (preview, choice) = sync.unwrap();
        // That computer went on for a moment after the stop, and what it was at
        // is over only once it has been looked at.
        let left = files(&there);
        assert_eq!(left > 0, in_part);
        let t = choice.tally;
        assert_eq!((t.removed_here, t.removed_there), (0, 0), "{direction:?}");
        assert_eq!(t.here + t.there, FILES - left, "{direction:?}");
        assert_eq!(choice.direction, direction);
        assert_eq!(preview.counts().removed_files, 0);
    }
    drop(holds);
}

/// How many files are in `dir`.
fn files(dir: &Path) -> u64 {
    let of = |e: std::fs::DirEntry| match e.path().is_dir() {
        true => files(&e.path()),
        false => 1,
    };
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    all.map(of).sum()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_was_on_its_way_out_comes_back_as_a_new_one() {
    comes_back_as_a_new_one(false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_of_which_a_part_went_as_it_was_stopped_comes_back_too() {
    comes_back_as_a_new_one(true).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_push_to_a_computer_that_hangs_stops() {
    stops(Direction::Push).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pull_from_a_computer_that_hangs_stops() {
    stops(Direction::Pull).await;
}
