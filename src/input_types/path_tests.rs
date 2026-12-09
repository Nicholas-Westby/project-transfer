use super::*;
use std::fs;

fn written(value: &str) -> Result<(), String> {
    check(value, None)
}

#[test]
fn a_path_from_the_folder_fits() {
    for v in [
        "notes.txt",
        "data/report.csv",
        "./notes.txt",
        "data/",
        "a/./b",
        "a//b",
        "data\\report.csv",
        "with space/and ünïcode.txt",
        "a..b/c",
        ".hidden/..x",
    ] {
        assert_eq!(written(v), Ok(()), "{v}");
    }
}

#[test]
fn stepping_out_is_refused_however_it_is_written() {
    for v in [
        "..",
        "../x",
        "a/../../x",
        "a/..",
        "a/b/../c",
        "..\\x",
        "a\\..\\..\\x",
        "./../x",
    ] {
        assert_eq!(
            written(v).unwrap_err(),
            "It steps out of a folder with \"..\".",
            "{v}"
        );
    }
}

#[test]
fn a_path_from_anywhere_else_is_refused() {
    for v in ["/etc/hosts", "/", "\\\\server\\share\\x", "\\x"] {
        assert_eq!(
            written(v).unwrap_err(),
            "It starts at the top of a disk.",
            "{v}"
        );
    }
    for v in ["C:\\Users", "c:/x", "C:", "D:notes.txt"] {
        assert_eq!(
            written(v).unwrap_err(),
            "It starts with a drive letter.",
            "{v}"
        );
    }
    for v in ["~", "~/notes.txt", "~ada/notes.txt", "~\\x"] {
        assert_eq!(
            written(v).unwrap_err(),
            "It starts at a home folder.",
            "{v}"
        );
    }
    assert!(written("a\0b").is_err());
}

#[test]
fn a_name_windows_would_read_as_another_is_refused_everywhere() {
    // Windows drops a dot or a space from the end of a name, so `out.`
    // opens `out`, which the check on disk never looked at.
    for v in [
        "out./x",
        "data/notes.",
        "a /b",
        "notes.txt ",
        "a/... /b",
        "....",
        "x/. /y",
    ] {
        assert_eq!(
            written(v).unwrap_err(),
            "A name in it ends with a dot or a space, which Windows leaves off.",
            "{v:?}"
        );
    }
    for v in ["./x", "a/./b", ".hidden", "a.b/c d/e"] {
        assert_eq!(written(v), Ok(()), "{v:?}");
    }
}

#[test]
fn a_path_a_command_could_take_for_an_option_is_refused() {
    for v in ["-rf", "--force", "-"] {
        assert_eq!(
            written(v).unwrap_err(),
            "It starts with a dash, which a command could take for an option. Put ./ in \
             front of it.",
            "{v}"
        );
    }
    assert_eq!(written("./-rf"), Ok(()));
    assert_eq!(written("data/-x"), Ok(()));
}

#[test]
fn a_tilde_later_in_the_path_is_only_a_name() {
    assert_eq!(written("backup~/x"), Ok(()));
    assert_eq!(written("a/~b"), Ok(()));
}

#[test]
fn what_is_not_there_yet_fits() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(check("new/folder/out.csv", Some(dir.path())), Ok(()));
    fs::create_dir(dir.path().join("data")).unwrap();
    fs::write(dir.path().join("data/a.txt"), "x").unwrap();
    assert_eq!(check("data/a.txt", Some(dir.path())), Ok(()));
    assert_eq!(check("data/a.txt/below", Some(dir.path())), Ok(()));
    assert_eq!(check("data/", Some(dir.path())), Ok(()));
}

#[test]
fn a_folder_that_is_gone_fits_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let gone = dir.path().join("gone");
    assert_eq!(
        check("a.txt", Some(&gone)).unwrap_err(),
        "The folder it would be in could not be read."
    );
}

#[cfg(unix)]
mod links {
    use super::*;
    use std::os::unix::fs::symlink;

    const OUT: &str = "It passes through a link that leads out of the folder.";

    /// A project folder beside a folder that is none of its business.
    fn folders() -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("project");
        fs::create_dir_all(project.join("data")).unwrap();
        fs::create_dir(dir.path().join("elsewhere")).unwrap();
        fs::write(dir.path().join("elsewhere/secret.txt"), "x").unwrap();
        (dir, project)
    }

    #[test]
    fn a_link_out_of_the_folder_is_refused() {
        let (dir, project) = folders();
        symlink(dir.path().join("elsewhere"), project.join("out")).unwrap();
        symlink(
            dir.path().join("elsewhere/secret.txt"),
            project.join("data/s"),
        )
        .unwrap();
        for v in ["out", "out/secret.txt", "out/new.txt", "data/s", "./out/"] {
            assert_eq!(check(v, Some(&project)).unwrap_err(), OUT, "{v}");
        }
    }

    #[test]
    fn a_link_to_nothing_is_refused_since_writing_would_follow_it() {
        let (dir, project) = folders();
        symlink(dir.path().join("elsewhere/not-yet"), project.join("later")).unwrap();
        symlink("../../elsewhere/not-yet", project.join("data/rel")).unwrap();
        let nothing = "It passes through a link to something that is not there, so where it \
                       ends can't be told.";
        assert_eq!(check("later", Some(&project)).unwrap_err(), nothing);
        assert_eq!(check("data/rel", Some(&project)).unwrap_err(), nothing);
        // Also when what is missing would be inside the folder.
        symlink("data/not-yet", project.join("inside")).unwrap();
        assert_eq!(check("inside", Some(&project)).unwrap_err(), nothing);
    }

    #[test]
    fn a_link_that_stays_inside_fits() {
        let (_dir, project) = folders();
        fs::write(project.join("data/a.txt"), "x").unwrap();
        symlink("data", project.join("current")).unwrap();
        symlink(project.join("data/a.txt"), project.join("a")).unwrap();
        for v in ["current", "current/a.txt", "current/new.txt", "a"] {
            assert_eq!(check(v, Some(&project)), Ok(()), "{v}");
        }
    }

    #[test]
    fn a_link_inside_that_leads_on_to_a_link_out_is_refused() {
        let (dir, project) = folders();
        symlink(dir.path().join("elsewhere"), project.join("data/out")).unwrap();
        symlink("data", project.join("current")).unwrap();
        assert_eq!(
            check("current/out/secret.txt", Some(&project)).unwrap_err(),
            OUT
        );
    }

    #[test]
    fn the_folder_itself_may_be_reached_through_a_link() {
        let (dir, project) = folders();
        symlink(&project, dir.path().join("alias")).unwrap();
        let alias = dir.path().join("alias");
        assert_eq!(check("data/new.txt", Some(&alias)), Ok(()));
    }
}
