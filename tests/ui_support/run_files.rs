//! Files that go with a run, as they are on a disk: notes and screenshots
//! for a release, and what a sheet shows nothing of.

use super::pictures;
use super::remote::HOOKS;
use egui_kittest::Harness;
use project_transfer::core::{Given, Kept, Outcome, OutputLine, PastFile, PastRun, RunClock};
use project_transfer::core::{Supplied, SuppliedFile, UiState};
use project_transfer::model::groups::Row;
use project_transfer::pictures::still::Ask;
use project_transfer::run_files::{Look, Preview, Previews};
use project_transfer::ui::App;
use project_transfer::viewer::Body;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Duration;

pub const NOTES: &str = "\
# Garden planner 1.4

The planner moves to the new server on Friday, 9 January.

## What is new

- Beds can be turned: drag the dot at the corner of one.
- The pond has a depth, which the shopping list goes by.
- Sign in with a code instead of a password.

## Before you start

1. Tell the others that the old address stops working.
2. Run `./backup.sh --all` and wait for \"Done\".
3. Check that the login page shows no errors (see login-error.png).

Seeds that were ordered before the move keep their numbers, and nobody has to sign in again.
";

/// Writes `bytes` as `name` in `dir` and says where that is. A file that
/// holds them already stays as it is: tests that run side by side read the
/// same ones, and each is empty for a moment as it is written.
pub fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    static ONE: Mutex<()> = Mutex::new(());
    let at = dir.join(name);
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    if std::fs::read(&at).is_ok_and(|there| there == bytes) {
        return at;
    }
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(&at, bytes).unwrap();
    at
}

/// The start of a video, of which no system makes a still.
pub const VIDEO: &[u8] = b"\0\0\0\x18ftypmp42\0\0\0\0mp42isom\0\0\0\0";
pub const ZIP: &[u8] = b"PK\x03\x04\x14\0\0\0\x08\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";

/// A folder for files that stay where they are for as long as the tests run,
/// and after them until the next do.
pub fn folder() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("run files")
}

/// The files of a release: its notes, two screenshots, a video and an
/// archive.
pub fn release() -> [PathBuf; 5] {
    static FILES: LazyLock<[PathBuf; 5]> = LazyLock::new(|| {
        let dir = folder().join("release");
        [
            write(&dir, "release-notes.md", NOTES.as_bytes()),
            write(&dir, "login.png", &pictures::login(false)),
            write(&dir, "login-error.png", &pictures::login(true)),
            write(&dir, "how to turn a bed.mp4", VIDEO),
            write(&dir, "plans.zip", &[ZIP, &[0; 48_000]].concat()),
        ]
    });
    FILES.clone()
}

/// The files at `paths` as they came for the input called `name`.
pub fn supplied(name: &str, paths: &[PathBuf]) -> Supplied {
    let files = paths.iter().map(|path| SuppliedFile {
        name: path.file_name().unwrap().to_string_lossy().into_owned(),
        size: std::fs::metadata(path).map_or(0, |m| m.len()),
        path: path.clone(),
    });
    Supplied {
        name: name.into(),
        given: Given::Files(files.collect()),
    }
}

/// `path` as the history has it once it went with a run for `input`.
pub fn past(input: &str, path: &Path) -> PastFile {
    let preview = Preview::of_file(path, Ask::USER).for_history();
    let name = path.file_name().unwrap().to_string_lossy();
    PastFile::with(input, &name, preview.size, Kept::Preview(preview.into()))
}

/// Two runs of the seed's Install git hooks that got files: the newer one
/// all of a release, and an older one whose previews made room for it.
pub fn history(s: &mut UiState) {
    let row = Row::Here(HOOKS);
    let files = release();
    let video = match pictures::video(Some(&pictures::plan()), 4_812_000)
        .pane
        .body
    {
        Body::Picture(still) => Look::Picture(still),
        _ => unreachable!("it has a still"),
    };
    let video = Preview {
        size: 4_812_000,
        look: video,
    };
    let newer = vec![
        past("INPUT_NOTES", &files[0]),
        past("INPUT_SHOTS", &files[1]),
        past("INPUT_SHOTS", &files[2]),
        PastFile::with(
            "INPUT_SHOTS",
            "how to turn a bed.mp4",
            video.size,
            Kept::Preview(video.into()),
        ),
        past("INPUT_PLANS", &files[4]),
    ];
    let older = vec![PastFile::with(
        "INPUT_NOTES",
        "release-notes.md",
        3_410,
        Kept::Dropped,
    )];
    for (n, version, files) in [(0, "v1.3.0", older), (1, "v1.4.0", newer)] {
        let mut run = PastRun::new(s.projects[0].id, row, "You".into()).with_files(files);
        run.at_ms = 1_780_000_000_000 + n * 93_000;
        run.clock = RunClock::at(Duration::from_millis(1_204));
        run.parameter("INPUT_VERSION", version);
        let id = run.id;
        s.history.start(run);
        s.history
            .print(id, &OutputLine::new(false, "Published"), false);
        s.history.finish(id, Outcome::Exited(0));
    }
}

/// Runs frames until all the files in sight are read. Each that is read has
/// the window drawn again, which in the middle of a click comes to more
/// frames than `Harness::run` allows.
pub fn until_read(h: &mut Harness<'static, App>, previews: &Previews) {
    loop {
        h.run_ok();
        if !previews.reads() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    h.run_ok();
}
