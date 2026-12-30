use super::*;

fn read(path: &str) -> Option<String> {
    let name = plain(Path::new(path))?;
    String::from_utf16(name.strip_suffix(&[0])?).ok()
}

#[test]
fn a_path_reads_as_the_shell_writes_it() {
    for (path, want) in [
        (r"C:\plans\tour.mp4", r"C:\plans\tour.mp4"),
        (r"C:\plans\docs/tour.mp4", r"C:\plans\docs\tour.mp4"),
        (r"\\?\C:\plans\tour.mp4", r"C:\plans\tour.mp4"),
        (r"\\?\C:\a b\.git\TOUR.x.MP4", r"C:\a b\.git\TOUR.x.MP4"),
        (r"\\?\UNC\shed\plans\a.mp4", r"\\shed\plans\a.mp4"),
        (r"\\shed\plans\a.mp4", r"\\shed\plans\a.mp4"),
    ] {
        assert_eq!(read(path).as_deref(), Some(want), "{path}");
    }
}

/// Whoever opens one would be told to try again, on and on.
#[test]
fn a_file_that_nothing_here_makes_thumbnails_for_has_none_and_is_not_late() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("plan.no-such-kind");
    std::fs::write(&path, b"%PDF-1.4\n\0").expect("a file");
    // A computer that is busy may take its time to say so.
    let made = (0..3).find_map(|_| made(&path, Sort::Document).ok());
    assert!(made.expect("an answer in time").is_none());
}

/// The shell would read `C:\plans\tour.mp4` for the first of these, whoever
/// put that there.
#[test]
fn a_path_that_the_shell_reads_as_another_is_none() {
    for path in [
        r"\\?\C:\plans.\tour.mp4",
        r"\\?\C:\plans \tour.mp4",
        r"\\?\C:\plans\tour.mp4.",
        r"\\?\C:\plans\tour.mp4 ",
        r"\\?\UNC\shed\plans\old.\a.mp4",
        r"\\?\C:\plans\nul.mp4",
        r"\\?\C:\plans\tour.txt:a.mp4",
        r"\\?\C:\plans\..\tour.mp4",
        r"C:\plans\..\tour.mp4",
        r"\\.\COM1\a.mp4",
        r"C:tour.mp4",
        r"\plans\tour.mp4",
        r"plans\tour.mp4",
        "C:\\plans\\a\0b.mp4",
        "",
    ] {
        assert_eq!(read(path), None, "{path}");
    }
}
