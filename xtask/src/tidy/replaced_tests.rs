use super::super::fake::*;
use super::*;

const LIB: &str = "lib-project_transfer";
const TEST: &str = "test-integration-test-peer-names";

#[test]
fn a_build_with_other_dependencies_goes_with_all_its_files() {
    let folder = Folder::new();
    folder.build("project-transfer-a1", TEST, &[ANYHOW], 100);
    folder.build("project-transfer-a2", TEST, &[ANYHOW, IMAGE], 200);
    folder.build(
        "project-transfer-a3",
        TEST,
        &[(3, "anyhow", 10), IMAGE],
        300,
    );
    // Another target's, which nothing has replaced, however old it is.
    folder.build("project-transfer-a4", LIB, &[ANYHOW], 50);
    folder.incremental("peer_names-1first", 98);
    folder.incremental("peer_names-2second", 198);
    folder.incremental("peer_names-3third", 298);
    folder.incremental("project_transfer-4lib", 45);
    let cleared = folder.clear();
    assert_eq!(folder.left(), builds(&["a3", "a4"]));
    assert_eq!(
        folder.left_incremental(),
        ["peer_names-3third", "project_transfer-4lib"]
    );
    assert_eq!((cleared.builds, cleared.incremental), (2, 2));
    assert_eq!(folder.clear(), Cleared::default());
}

#[test]
fn a_build_for_another_version_goes() {
    let folder = Folder::new();
    for (name, ended) in [("a1", 100), ("a2", 200), ("a3", 300)] {
        folder.build(&format!("project-transfer-{name}"), LIB, &[ANYHOW], ended);
    }
    folder.version("project_transfer-00000000000000a1", "1.0.1");
    folder.version("project_transfer-00000000000000a2", "1.0.2");
    folder.version("project_transfer-00000000000000a3", "1.0.2");
    folder.clear();
    assert_eq!(folder.left(), builds(&["a2", "a3"]));
}

/// A test names the library the same way whatever its version, so only which
/// build of it went into the test tells.
#[test]
fn a_test_made_from_a_replaced_library_goes_once_it_has_a_newer_build() {
    let library = |hash: u64| (9, "project_transfer", hash);
    for (first, left) in [
        ("1.0.1", &["a2", "b2", "b3"][..]),
        ("1.0.2", &["a1", "a2", "b1", "b2", "b3"]),
    ] {
        let folder = Folder::new();
        folder.build("project-transfer-a1", LIB, &[ANYHOW], 100);
        folder.build("project-transfer-b1", TEST, &[library(0xa1)], 110);
        let other = "test-integration-test-not-built-since";
        folder.build("project-transfer-b3", other, &[library(0xa1)], 120);
        folder.build("project-transfer-a2", LIB, &[ANYHOW], 200);
        folder.build("project-transfer-b2", TEST, &[library(0xa2)], 210);
        folder.version("project_transfer-00000000000000a1", first);
        folder.version("project_transfer-00000000000000a2", "1.0.2");
        folder.clear();
        assert_eq!(folder.left(), builds(left));
    }
}

#[test]
fn a_build_whose_dependencies_were_only_built_another_way_stays() {
    let folder = Folder::new();
    folder.build("xtask-a1", "bin-xtask", &[ANYHOW, IMAGE], 100);
    folder.build("xtask-a2", "bin-xtask", &[(1, "anyhow", 77), IMAGE], 200);
    folder.incremental("xtask-1first", 95);
    folder.incremental("xtask-2second", 195);
    assert_eq!(folder.clear(), Cleared::default());
    assert_eq!(folder.left(), builds(&["a1", "a2"]));
    assert_eq!(folder.left_incremental().len(), 2);
}

#[test]
fn a_try_with_a_crate_since_taken_out_goes_though_it_is_the_newest() {
    let folder = Folder::new();
    folder.build("project-transfer-a1", LIB, &[ANYHOW], 100);
    folder.build("project-transfer-a2", LIB, &[ANYHOW, (4, "tried", 1)], 200);
    folder.clear();
    assert_eq!(folder.left(), builds(&["a1"]));
}

#[test]
fn neither_of_two_builds_of_the_same_moment_is_the_older() {
    let folder = Folder::new();
    folder.build("project-transfer-a1", LIB, &[ANYHOW], 100);
    folder.build("project-transfer-a2", LIB, &[ANYHOW, IMAGE], 100);
    assert_eq!(folder.clear(), Cleared::default());
}

/// `md-5` is `md5` in the code, which only its own record says here.
#[test]
fn a_dependency_whose_library_has_another_name_is_known() {
    let folder = Folder::new();
    folder.build("project-transfer-a1", LIB, &[ANYHOW], 100);
    folder.build("project-transfer-a2", LIB, &[ANYHOW, (5, "md5", 1)], 200);
    let record = ".fingerprint/md-5-00000000000000b1/lib-md5";
    write(&folder.path(record), "", at(150));
    folder.clear();
    let left: Vec<_> = folder.left().into_iter().map(|(hash, _)| hash).collect();
    assert_eq!(left, ["a2", "b1"]);
}

#[test]
fn builds_made_in_another_way_do_not_replace_each_other() {
    let folder = Folder::new();
    folder.build("xtask-a1", "bin-xtask", &[ANYHOW], 100);
    folder.build("xtask-a2", "bin-xtask", &[IMAGE], 200);
    let json = folder.path(".fingerprint/xtask-00000000000000a2/bin-xtask.json");
    let text = std::fs::read_to_string(&json).unwrap();
    std::fs::write(&json, text.replace("\"profile\":6", "\"profile\":66")).unwrap();
    folder.build("xtask-a3", "test-bin-xtask", &[ANYHOW, IMAGE], 300);
    folder.clear();
    assert_eq!(folder.left(), builds(&["a1", "a2", "a3"]));
}

#[test]
fn a_record_that_does_not_hold_one_readable_build_stays_with_its_files() {
    let folder = Folder::new();
    for (name, ended) in [("a1", 100), ("a2", 110), ("a3", 120), ("a4", 130)] {
        folder.build(&format!("project-transfer-{name}"), LIB, &[IMAGE], ended);
    }
    folder.build("project-transfer-a5", LIB, &[ANYHOW], 500);
    let record = |hash: &str| folder.path(&format!(".fingerprint/project-transfer-{hash:0>16}"));
    std::fs::write(record("a1").join(format!("{LIB}.json")), "{\"deps\":").unwrap();
    std::fs::write(record("a2").join("bin-project-transfer.json"), "{}").unwrap();
    std::fs::write(record("a3").join(format!("{LIB}.json")), "{\"deps\":[]}").unwrap();
    std::fs::remove_file(record("a4").join("invoked.timestamp")).unwrap();
    // Whose this is can't be told while such a record has the same crate.
    folder.incremental("project_transfer-1first", 95);
    assert_eq!(folder.clear(), Cleared::default());
    assert_eq!(folder.left(), builds(&["a1", "a2", "a3", "a4", "a5"]));
    assert_eq!(folder.left_incremental().len(), 1);
}

#[test]
fn other_packages_and_build_scripts_keep_theirs() {
    let folder = Folder::new();
    folder.build("project-transfer-a1", LIB, &[ANYHOW], 100);
    folder.build("project-transfer-a2", LIB, &[ANYHOW, IMAGE], 200);
    folder.build(
        "project-transfer-kit-b1",
        "lib-project_transfer_kit",
        &[],
        10,
    );
    folder.build(
        "project-transfer-kit-b2",
        "lib-project_transfer_kit",
        &[IMAGE],
        20,
    );
    for (hash, ended) in [("c1", 100), ("c2", 200)] {
        for kind in ["build-script-build-script-build", "example-shown"] {
            let record = format!(
                ".fingerprint/project-transfer-{hash:0>15}{}/{kind}",
                kind.len() % 10
            );
            write(&folder.path(&record), "", at(ended));
            write(&folder.path(&format!("{record}.json")), "{}", at(ended));
        }
    }
    // The hash alone does not make a file the build's.
    write(
        &folder.path("deps/libother-00000000000000a1.rlib"),
        "",
        at(100),
    );
    folder.incremental("project_transfer_kit-1kit", 500);
    folder.incremental("build_script_build-1script", 500);
    let scripts = folders_in(&folder.path(".fingerprint")).len();
    assert_eq!(folder.clear().builds, 1);
    assert_eq!(folders_in(&folder.path(".fingerprint")).len(), scripts - 1);
    let a1: Vec<_> = folder
        .left()
        .into_iter()
        .filter(|(h, _)| h == "a1")
        .collect();
    assert_eq!(a1, [("a1".to_string(), 1)]);
    assert_eq!(folder.left_incremental().len(), 2);
}

/// Its record was begun again after the last build that worked.
#[test]
fn what_a_failed_compile_left_since_belongs_to_the_build_that_stays() {
    let folder = Folder::new();
    folder.build("project-transfer-a1", LIB, &[ANYHOW], 100);
    let begun = ".fingerprint/project-transfer-00000000000000a1/invoked.timestamp";
    write(&folder.path(begun), "", at(400));
    folder.incremental("project_transfer-1before", 50);
    folder.incremental("project_transfer-2since", 9000);
    assert_eq!(folder.clear().incremental, 1);
    assert_eq!(folder.left_incremental(), ["project_transfer-2since"]);
}

#[cfg(unix)]
#[test]
fn a_link_is_not_followed() {
    use std::os::unix::fs::symlink;
    let (folder, elsewhere) = (Folder::new(), Folder::new());
    folder.build("project-transfer-a1", LIB, &[ANYHOW], 100);
    folder.build("project-transfer-a2", LIB, &[ANYHOW, IMAGE], 200);
    elsewhere.build("project-transfer-a3", LIB, &[ANYHOW], 90);
    elsewhere.incremental("project_transfer-9old", 9);
    let linked = [
        ".fingerprint/project-transfer-00000000000000a3",
        "incremental/project_transfer-9old",
    ];
    std::fs::create_dir(folder.path("incremental")).unwrap();
    for name in linked {
        symlink(elsewhere.path(name), folder.path(name)).unwrap();
    }
    let beside = folder.path("deps/project_transfer-00000000000000a1.dSYM");
    symlink(elsewhere.path("deps"), &beside).unwrap();
    symlink(
        elsewhere.path("deps"),
        folder.path(".fingerprint/project-transfer-00000000000000a1/link"),
    )
    .unwrap();
    assert_eq!(folder.clear().builds, 1);
    assert_eq!(elsewhere.left(), builds(&["a3"]));
    assert_eq!(elsewhere.left_incremental(), ["project_transfer-9old"]);
    assert!(beside.is_symlink());
    assert!(linked.iter().all(|name| folder.path(name).is_symlink()));
}

/// Windows can't remove a program that runs, and the xtask that tidies does.
#[test]
fn the_build_of_the_running_xtask_stays() {
    let folder = Folder::new();
    folder.build("xtask-a1", "bin-xtask", &[ANYHOW], 100);
    folder.build("xtask-a2", "bin-xtask", &[ANYHOW, IMAGE], 200);
    let program = format!(
        "deps/xtask-00000000000000a1{}",
        std::env::consts::EXE_SUFFIX
    );
    let running = folder.path("xtask");
    std::fs::hard_link(folder.path(&program), &running).unwrap();
    let cleared = clear(folder.0.path(), &workspace(), true, Some(&running)).unwrap();
    assert_eq!(cleared, Cleared::default());
    assert_eq!(folder.clear().builds, 1);
}

/// Another workspace may build there too, with an xtask of its own.
#[test]
fn in_a_shared_target_only_the_apps_builds_are_judged() {
    let folder = Folder::new();
    folder.build("xtask-a1", "bin-xtask", &[(4, "theirs", 1)], 100);
    folder.build("project-transfer-a2", LIB, &[ANYHOW], 100);
    folder.build("project-transfer-a3", LIB, &[ANYHOW, IMAGE], 200);
    folder.incremental("project_transfer-1first", 95);
    let cleared = clear(folder.0.path(), &workspace(), false, None).unwrap();
    assert_eq!((cleared.builds, cleared.incremental), (1, 0));
    assert_eq!(folder.left(), builds(&["a1", "a3"]));
}

#[test]
fn a_folder_without_builds_has_nothing_to_clear() {
    assert_eq!(Folder::new().clear(), Cleared::default());
}
