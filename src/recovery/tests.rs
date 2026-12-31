use super::capture::Capture;
use super::*;
use std::fs;

fn setup() -> (tempfile::TempDir, History, Capture) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("repo");
    fs::create_dir(&root).unwrap();
    let h = History::new(tmp.path());
    let capture = Capture::new(h.clone(), &root, "App");
    (tmp, h, capture)
}

#[test]
fn snapshots_survive_restart_and_restoring_never_overwrites() {
    let (tmp, h, c) = setup();
    let src = tmp.path().join("repo/file.txt");
    fs::write(&src, "first").unwrap();
    c.before(&src, false).unwrap();
    fs::write(&src, "second").unwrap();
    c.before(&src, true).unwrap();
    fs::remove_file(&src).unwrap();
    let second = History::new(tmp.path());
    let listing = second.list().unwrap();
    let [newest, first] = listing.versions.as_slice() else {
        panic!()
    };
    assert_eq!(second.restore(newest, None).unwrap(), src);
    assert_eq!(fs::read_to_string(&src).unwrap(), "second");
    let recovered = second.restore(first, None).unwrap();
    assert!(recovered.ends_with("file (recovered).txt"));
    assert_eq!(fs::read_to_string(recovered).unwrap(), "first");
    let export = tmp.path().join("out");
    let copy = second.restore(newest, Some(&export)).unwrap();
    assert_eq!(fs::read_to_string(copy).unwrap(), "second");
    assert_eq!(fs::read_to_string(&src).unwrap(), "second");
    second.clear().unwrap();
    assert!(second.list().unwrap().versions.is_empty());
    assert!(second.restore(first, None).is_err());
    assert_eq!(fs::read_dir(&h.dir).unwrap().count(), 0);
    assert_eq!(fs::read_to_string(&src).unwrap(), "second");
}

#[test]
fn lowering_the_limit_trims_oldest_and_one_oversize_file_cannot_empty_history() {
    let (tmp, h, c) = setup();
    let save = |name: &str, n| {
        let path = tmp.path().join("repo").join(name);
        fs::write(&path, vec![0u8; n]).unwrap();
        c.before(&path, true).unwrap();
    };
    save("one", 450_000);
    save("two", 450_000);
    save("three", 450_000);
    h.configure(Preferences {
        enabled: true,
        limit_mb: 1,
    })
    .unwrap();
    assert_eq!(h.list().unwrap().versions.len(), 2);
    save("four", 450_000);
    save("too large", 1_500_000);
    let list = h.list().unwrap();
    assert!(list.used <= 1_000_000);
    assert_eq!(list.skipped, 1);
    assert_eq!(
        list.versions
            .iter()
            .map(|v| v.rel.as_str())
            .collect::<Vec<_>>(),
        ["four", "three"]
    );
    h.configure(Preferences {
        enabled: false,
        limit_mb: 1,
    })
    .unwrap();
    save("off", 500);
    assert_eq!(h.list().unwrap().versions, list.versions);
}

#[cfg(unix)]
#[test]
fn capture_skips_links_and_restore_cannot_follow_one_out_of_the_project() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let (tmp, h, c) = setup();
    let src = tmp.path().join("repo/src");
    let outside = tmp.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::create_dir(&src).unwrap();
    fs::write(outside.join("secret"), "secret").unwrap();
    symlink(&outside, src.join("linked")).unwrap();
    fs::write(src.join("script"), "abc").unwrap();
    fs::set_permissions(src.join("script"), fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(src.join("half.pt-tmp"), "unfinished").unwrap();
    c.before(&src, true).unwrap();
    let list = h.list().unwrap();
    assert_eq!(list.versions.len(), 1);
    let version = &list.versions[0];
    assert_eq!(version.rel, "src/script");
    assert_eq!(
        h.file(version.id).metadata().unwrap().permissions().mode() & 0o077,
        0
    );
    fs::remove_dir_all(&src).unwrap();
    symlink(&outside, &src).unwrap();
    assert!(h.restore(version, None).is_err());
    assert!(!outside.join("script").exists());
    fs::remove_file(&src).unwrap();
    let path = h.restore(version, None).unwrap();
    assert_ne!(path.metadata().unwrap().permissions().mode() & 0o100, 0);
}

/// A large file goes over in parts, and its user can choose Stop meanwhile.
#[test]
fn a_copy_that_is_stopped_half_way_leaves_nothing_behind() {
    let (tmp, h, _) = setup();
    let film = tmp.path().join("repo/film.bin");
    let size = 40 << 20;
    fs::File::create(&film).unwrap().set_len(size).unwrap();
    disk::directory(&h.dir, true).unwrap();
    let save = |part: u32| {
        let asked = std::cell::Cell::new(0);
        let stopped = || asked.replace(asked.get() + 1) == part;
        let src = fs::File::open(&film).unwrap();
        disk::save(&h.dir, &h.file(1), b"head", src, size, &stopped).unwrap()
    };
    assert!(!save(0) && !save(2));
    assert_eq!(fs::read_dir(&h.dir).unwrap().count(), 0);
    assert!(save(9));
    assert_eq!(h.file(1).metadata().unwrap().len(), size + 4);
}

#[test]
fn corrupt_copies_do_not_create_partial_files_and_can_still_be_cleared() {
    let (tmp, h, c) = setup();
    let path = tmp.path().join("repo/f");
    fs::write(&path, "theirs").unwrap();
    c.before(&path, true).unwrap();
    let version = h.list().unwrap().versions.remove(0);
    fs::remove_file(&path).unwrap();
    fs::write(h.file(version.id), "bad").unwrap();
    assert!(h.restore(&version, None).is_err());
    assert!(!path.exists());
    let opened = History::new(tmp.path());
    assert!(opened.list().is_err());
    opened.clear().unwrap();
    assert!(opened.list().unwrap().versions.is_empty());
}

#[test]
fn the_store_cannot_be_transferred_or_recursively_captured() {
    let (tmp, h, _) = setup();
    assert!(h.check_root(tmp.path()).is_err());
    assert!(h.check_root(&h.dir).is_err());
    assert!(h.check_root(&tmp.path().join("repo")).is_ok());
}

#[test]
fn a_folder_that_is_not_there_yet_cannot_go_in_the_store() {
    let (tmp, h, c) = setup();
    let home = tmp.path();
    let refused = |h: &History| {
        // Neither is there yet, as when a peer's push brings a new folder.
        assert!(h.check_root(&h.dir.join("new/project")).is_err());
        // Most disks on Windows and macOS take one case for another.
        assert!(h.check_root(&home.join("RECOVERY/new")).is_err());
        assert!(h.check_root(&home.join("gone/../recovery/new")).is_err());
        // A name that only starts as the store's does is another folder.
        assert!(h.check_root(&home.join("recovery-notes")).is_ok());
        assert!(h.check_root(&home.join("repo/not/there/yet")).is_ok());
    };
    refused(&h);
    let file = home.join("repo/f");
    fs::write(&file, "kept").unwrap();
    c.before(&file, true).unwrap();
    assert!(h.dir.is_dir());
    refused(&h);
    let version = h.list().unwrap().versions.remove(0);
    assert!(h.restore(&version, Some(&h.dir)).is_err());
    assert!(h.restore(&version, Some(&h.dir.join("new"))).is_err());
    assert!(!h.dir.join("new").exists());
    assert_eq!(fs::read_dir(&h.dir).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn a_link_is_no_way_into_the_store() {
    let (tmp, h, c) = setup();
    let file = tmp.path().join("repo/f");
    fs::write(&file, "kept").unwrap();
    c.before(&file, true).unwrap();
    let link = tmp.path().join("repo/link");
    std::os::unix::fs::symlink(&h.dir, &link).unwrap();
    assert!(h.check_root(&link).is_err());
    assert!(h.check_root(&link.join("new")).is_err());
    let home = tmp.path().join("repo/home");
    std::os::unix::fs::symlink(tmp.path(), &home).unwrap();
    assert!(h.check_root(&home.join("recovery/new")).is_err());
    assert!(h.check_root(&home.join("repo")).is_ok());
}

#[cfg(unix)]
#[test]
fn a_restored_file_is_for_whoever_a_new_file_there_is_for() {
    use std::os::unix::fs::PermissionsExt;
    let (tmp, h, c) = setup();
    let mode = |p: &std::path::Path| p.metadata().unwrap().permissions().mode() & 0o777;
    let (notes, tool) = (tmp.path().join("repo/notes"), tmp.path().join("repo/tool"));
    fs::write(&notes, "text").unwrap();
    fs::write(&tool, "run").unwrap();
    // As this user's umask has a new file, and one that runs.
    let plain = mode(&notes);
    let runs = plain | ((plain & 0o444) >> 2);
    fs::set_permissions(&tool, fs::Permissions::from_mode(runs)).unwrap();
    for path in [&notes, &tool] {
        c.before(path, true).unwrap();
        fs::remove_file(path).unwrap();
    }
    let list = h.list().unwrap();
    let [newest, first] = list.versions.as_slice() else {
        panic!()
    };
    assert_eq!(mode(&h.restore(first, None).unwrap()), plain);
    assert_eq!(mode(&h.restore(newest, None).unwrap()), runs);
    let out = tmp.path().join("out");
    assert_eq!(mode(&h.restore(first, Some(&out)).unwrap()), plain);
}

#[cfg(unix)]
#[test]
fn a_copy_that_cannot_be_saved_does_not_say_where_the_store_is() {
    use std::os::unix::fs::PermissionsExt;
    let (tmp, h, c) = setup();
    let file = tmp.path().join("repo/f");
    fs::write(&file, "kept").unwrap();
    c.before(&file, true).unwrap();
    fs::set_permissions(&h.dir, fs::Permissions::from_mode(0o500)).unwrap();
    let refused = c.before(&file, true);
    fs::set_permissions(&h.dir, fs::Permissions::from_mode(0o700)).unwrap();
    // Root writes anywhere, and then there is nothing to check.
    let Err(e) = refused else { return };
    let said = e.to_string();
    assert!(said.contains("could not save a recovery copy"), "{said}");
    // A push sends these words to the computer that pushed.
    assert!(!said.contains(tmp.path().to_str().unwrap()), "{said}");
    assert!(!said.contains(".saving-"), "{said}");
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_is_not_blamed_on_the_store() {
    use std::os::unix::fs::PermissionsExt;
    let (tmp, h, c) = setup();
    let file = tmp.path().join("repo/f");
    fs::write(&file, "kept").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    // Root reads anything, and then there is nothing to check.
    let Err(e) = c.before(&file, false) else {
        return;
    };
    let said = e.to_string();
    assert!(said.contains("could not read its copy"), "{said}");
    assert!(!said.contains("free space"), "{said}");
    assert!(h.list().unwrap().versions.is_empty());
}
