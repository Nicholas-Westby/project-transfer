use super::*;
use std::time::{Duration, SystemTime};

#[test]
fn the_newest_backups_of_chains_are_kept_and_no_other_file_is_touched() {
    let dir = tempfile::tempdir().unwrap();
    let made = |name: &str, minutes: u64| {
        let path = dir.path().join(name);
        let file = std::fs::File::create(&path).unwrap();
        let written = SystemTime::UNIX_EPOCH + Duration::from_secs(60 * minutes);
        file.set_modified(written).unwrap();
    };
    made("project-transfer-2026-12-28.json", 1);
    made("project-transfer-2026-12-30.json", 3);
    made("project-transfer-2026-12-29.json", 2);
    made("project-transfer-2026-12-30-2.json", 4);
    // Older than all of them, and none of them.
    made("project-transfer-notes.json", 0);
    made("project-transfer-2026-12-30.txt", 0);
    drop_old(dir.path(), 2);
    let found = std::fs::read_dir(dir.path()).unwrap();
    let mut left: Vec<_> = found
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(
        left,
        [
            "project-transfer-2026-12-30-2.json",
            "project-transfer-2026-12-30.json",
            "project-transfer-2026-12-30.txt",
            "project-transfer-notes.json",
        ]
    );
}
