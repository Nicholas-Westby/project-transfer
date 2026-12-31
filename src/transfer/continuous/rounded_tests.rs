//! Passes to a disk with FAT. Each goes by the time that a file was sent
//! with (`Spare::times_as_sent`), and what comes after Stop by the disk's own.

use super::{Kept, Order, pass};
use crate::manifest::Reads;
use crate::model::Direction;
use crate::transfer::changed::Edit;
use crate::transfer::rounded::tests::{GARDEN, SAVED, Two, save, two};
use std::fs;
use uuid::Uuid;

/// Three passes, of which the first two bring a file each. The last one finds
/// nothing to do, nor anything to write down.
async fn passes(t: &Two) {
    let mut conn = t.conn().await;
    let mut kept = Kept::default();
    let mut order = Order {
        id: Uuid::new_v4(),
        peer: t.b.id,
        project: GARDEN,
        direction: t.way,
        spare: Default::default(),
        told: false,
        began: false,
        reads: Reads::Files,
    };
    let record = format!("baselines/{GARDEN}/{}.json", t.b.id);
    let record = t.a.store.root().join(record);
    let written = || record.metadata().unwrap().modified().unwrap();
    for (n, file) in ["plan.md", "z.md", "none"].into_iter().enumerate() {
        let before = written();
        if file != "none" {
            save(&t.from.join(file), "two!", SAVED + 60_000 * (n as i64 + 1));
        }
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let on = Default::default();
        let went = pass(&mut conn, &t.a, &order, &mut kept, |_| {}, tx, &on).await;
        let went = went.unwrap();
        assert_eq!(went.summary.files, u64::from(file != "none"));
        assert!(went.left.is_empty(), "{:?}", went.left);
        assert_eq!(written() == before, file == "none", "{file}");
        (order.told, order.began) = (true, true);
        order.reads = Reads::Lists;
    }
}

#[tokio::test]
async fn what_changes_after_stop_is_known_to_be_of_one_computer() {
    for way in [Direction::Push, Direction::Pull] {
        let t = two(way).await;
        passes(&t).await;
        assert_eq!(t.lists().await, [vec![], vec![], vec![]], "{way:?}");
        save(&t.from.join("plan.md"), "three", SAVED + 300_000);
        fs::remove_file(t.from.join("z.md")).unwrap();
        save(&t.to.join("old.md"), "theirs", SAVED + 300_000);
        let ours = vec![
            (Edit::Changed, "plan.md".to_owned()),
            (Edit::Removed, "z.md".into()),
        ];
        let theirs = vec![(Edit::Changed, "old.md".to_owned())];
        assert_eq!(t.lists().await, [ours, theirs, vec![]], "{way:?}");
    }
}

/// Each of them is one file still.
#[tokio::test]
async fn transfer_status_counts_what_passes_sent_once() {
    let t = two(Direction::Push).await;
    passes(&t).await;
    save(&t.to.join("old.md"), "theirs", SAVED + 300_000);
    assert_eq!(t.status().await, Some(Direction::Pull));
}
