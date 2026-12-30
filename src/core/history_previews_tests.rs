use super::super::UiState;
use super::super::history_files::PastFile;
use super::*;
use crate::pictures::samples::{png_that_says, quarters, stored, video};
use crate::pictures::{kind, still};
use crate::run_files::Look;
use image::ImageFormat;
use std::time::{Duration, Instant};
use tempfile::TempDir;

/// A folder with files for a run.
struct Run {
    dir: TempDir,
    files: Files,
}

impl Run {
    fn new() -> Run {
        Run {
            dir: tempfile::tempdir().unwrap(),
            files: Files::default(),
        }
    }

    /// Adds a file its user has here too if it is `own`, and else one that
    /// another computer sent.
    fn file(&mut self, name: &str, bytes: &[u8], own: bool) -> PathBuf {
        let at = self.dir.path().join(name);
        std::fs::write(&at, bytes).unwrap();
        let own = own.then(|| {
            let own = self.dir.path().join(format!("own {name}"));
            std::fs::write(&own, bytes).unwrap();
            own
        });
        self.add(name, at.clone(), own, None);
        at
    }

    fn add(&mut self, name: &str, at: PathBuf, own: Option<PathBuf>, seen: Option<Arc<Preview>>) {
        let file = PastFile::with("INPUT_FILES", name, 0, Kept::Soon);
        self.files.unread.push(Unread {
            slot: file.slot.clone(),
            at,
            own,
            seen,
        });
        self.files.listed.push(file);
    }

    /// Keeps them and has `then` happen before their previews are looked
    /// for.
    fn keep(mut self, then: impl FnOnce(&Path)) -> Vec<Kept> {
        let me = serde_json::json!({
            "id": uuid::Uuid::nil(),
            "name": "Desk",
            "projects_folder": "/",
        });
        let me = serde_json::from_value(me).unwrap();
        let ui = StateHandle::new(UiState::new(me, 0), None);
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(self.files.keep(&ui));
        then(self.dir.path());
        // A debug build takes its time over the largest picture, and more of
        // it while the computer is busy.
        let end = Instant::now() + Duration::from_secs(300);
        let soon = |f: &PastFile| matches!(f.kept(), Kept::Soon);
        while self.files.listed.iter().any(soon) {
            assert!(Instant::now() < end, "a preview is still being made");
            std::thread::sleep(Duration::from_millis(5));
        }
        self.files.listed.iter().map(PastFile::kept).collect()
    }
}

fn look(kept: &Kept) -> &Look {
    match kept {
        Kept::Preview(p) => &p.look,
        _ => panic!("no preview"),
    }
}

fn text(kept: &Kept) -> &str {
    match look(kept) {
        Look::Text(e) => &e.text,
        _ => panic!("no text"),
    }
}

fn picture(side: u32) -> Vec<u8> {
    let image = quarters(
        [side, side],
        [[200, 30, 30], [30, 200, 30], [30, 30, 200], [9; 3]],
    );
    stored(&image, ImageFormat::Png)
}

/// The command may change its files or remove them, and what it leaves goes
/// with the run.
#[test]
fn a_file_is_kept_as_it_was_before_the_run() {
    let mut run = Run::new();
    let notes = run.file("notes.md", b"# Ready\nTell the others\n", false);
    let shot = run.file("login.png", &picture(900), false);
    let kept = run.keep(|_| {
        std::fs::write(&notes, "changed").unwrap();
        std::fs::remove_file(&shot).unwrap();
    });
    assert_eq!(text(&kept[0]), "# Ready\nTell the others");
    let Look::Picture(shown) = look(&kept[1]) else {
        panic!("no picture")
    };
    assert_eq!(shown.facts(), "900 × 900 PNG");
    assert_eq!(shown.pixels.largest().resolution(), [512, 512]);
}

/// A video that another computer sent is never handed to the system by
/// itself. This computer's user gets a still of their own, where the system
/// makes one (`pictures::still`).
#[test]
fn only_a_file_of_this_computers_user_goes_to_the_system() {
    let mut run = Run::new();
    let clip = video::avi(&quarters([320, 240], [[90; 3]; 4]));
    run.file("clip.avi", &clip, false);
    let mine = run.file("mine.avi", &clip, true);
    // It may make none of such a file, or have no time for one now.
    let still = still::of(&mine, kind::of(&clip).unwrap(), Ask::USER);
    let kept = run.keep(|_| ());
    let named = |kept: &Kept| match look(kept) {
        Look::Nothing(what) => what.kind.map(|k| k.name),
        _ => None,
    };
    assert_eq!(named(&kept[0]), Some("AVI video"));
    if matches!(still, Ok(Some(_))) {
        assert!(matches!(look(&kept[1]), Look::Picture(p) if p.kind.name == "AVI video"));
    }
}

/// Its own copy may be gone by the time its still is made.
#[test]
fn a_file_that_went_meanwhile_says_what_it_was() {
    let mut run = Run::new();
    let clip = video::avi(&quarters([320, 240], [[90; 3]; 4]));
    let at = run.dir.path().join("clip.avi");
    std::fs::write(&at, &clip).unwrap();
    let gone = run.dir.path().join("gone.avi");
    run.add("clip.avi", at, Some(gone), None);
    let never = run.dir.path().join("never.txt");
    run.add("never.txt", never, None, None);
    let kept = run.keep(|_| ());
    assert!(matches!(look(&kept[0]), Look::Nothing(what) if what.kind.is_some()));
    assert!(matches!(kept[1], Kept::Nothing));
}

#[test]
fn what_its_user_saw_before_the_run_is_kept_without_reading_it_again() {
    let mut run = Run::new();
    let at = run.dir.path().join("login.png");
    std::fs::write(&at, picture(700)).unwrap();
    let seen = Arc::new(Preview::of_file(&at, Ask::USER));
    std::fs::write(&at, "changed").unwrap();
    run.add("login.png", at, None, Some(seen));
    let kept = run.keep(|_| ());
    let Look::Picture(shown) = look(&kept[0]) else {
        panic!("no picture")
    };
    assert_eq!(shown.pixels.largest().resolution(), [512, 512]);
}

/// The run waits for what is read, so a picture too large for that has no
/// preview where another computer sent it. Its own user's is read after.
#[test]
fn a_run_does_not_wait_for_large_files() {
    let mut large = picture(64);
    // What follows a picture's last part says nothing.
    large.resize(OF_A_FILE as usize + 1, 0);
    let mut run = Run::new();
    run.file("sent.png", &large, false);
    run.file("own.png", &large, true);
    // Its text shows by its start.
    let log = "a line of a log that goes on\n".repeat(400_000);
    run.file("run.log", log.as_bytes(), false);
    let kept = run.keep(|_| ());
    assert!(matches!(look(&kept[0]), Look::Nothing(what) if what.kind.is_some()));
    assert!(matches!(look(&kept[1]), Look::Picture(_)));
    assert!(text(&kept[2]).starts_with("a line of a log"));
}

/// A few bytes can say that they are many pixels, and nobody here chose or
/// looked at this one.
#[test]
fn a_picture_that_was_only_sent_shows_up_to_a_size() {
    let plain = |high: u32| {
        let image = image::GrayImage::new(4_000, high);
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, ImageFormat::Png).unwrap();
        bytes.into_inner()
    };
    let (large, small) = (plain(4_001), plain(4_000));
    assert!(large.len() < 100_000);
    let mut run = Run::new();
    run.file("sent.png", &large, false);
    run.file("own.png", &large, true);
    run.file("small.png", &small, false);
    let kept = run.keep(|_| ());
    assert!(matches!(look(&kept[0]), Look::Nothing(what) if what.why == Why::TooLarge));
    assert!(matches!(look(&kept[1]), Look::Picture(_)));
    assert!(matches!(look(&kept[2]), Look::Picture(_)));
}

/// The run waits while they are read. What no more is read of has no
/// preview, and is not even opened.
#[test]
fn a_run_reads_only_so_much_of_all_its_files() {
    let dir = tempfile::tempdir().unwrap();
    let text = "a line of a log that goes on\n".repeat(400);
    let unread = (0..5).map(|n| {
        let at = dir.path().join(format!("{n}.log"));
        std::fs::write(&at, &text).unwrap();
        Unread {
            slot: PastFile::with("INPUT_FILES", "a.log", 0, Kept::Soon).slot,
            at,
            own: None,
            seen: None,
        }
    });
    let long = text.len() as u64;
    let jobs = read(unread.collect(), 2 * long + 10);
    let took = jobs.iter().map(|(_, job)| {
        let part = job.part.as_ref();
        part.map(|p| p.bytes.len() as u64)
    });
    let took: Vec<_> = took.collect();
    assert_eq!(took, [Some(long), Some(long), Some(10), None, None]);
}

/// The run may be turned down yet, and it waits for this.
#[cfg(windows)]
#[test]
fn a_file_that_a_cloud_folder_keeps_online_is_not_fetched_for_its_preview() {
    use crate::run_files::preview::kept_online;
    let mut run = Run::new();
    let at = kept_online(run.dir.path().join("notes.md"), b"Ready");
    run.add("notes.md", at.clone(), Some(at), None);
    let jobs = read(std::mem::take(&mut run.files.unread), OF_A_RUN);
    assert!(jobs[0].1.part.is_none());
    for (slot, job) in jobs {
        slot.set(Kept::Preview(Arc::new(job.made().unwrap())));
    }
    assert!(matches!(look(&run.files.listed[0].kept()), Look::Online));
}

/// One that claims to be huge is turned down by its first bytes.
#[test]
fn a_picture_that_would_take_all_memory_has_no_preview() {
    let mut run = Run::new();
    run.file("bomb.png", &png_that_says(60_000, 60_000), false);
    let kept = run.keep(|_| ());
    assert!(matches!(look(&kept[0]), Look::Nothing(_)));
}

#[test]
fn only_so_much_waits_to_be_made() {
    static WAITS: AtomicU64 = AtomicU64::new(0);
    let small: Vec<_> = (0..64).map(|_| Room::take(&WAITS, 10)).collect();
    assert!(small.iter().all(Option::is_some), "each counts a mebibyte");
    assert!(Room::take(&WAITS, 1).is_none());
    drop(small);
    assert_eq!(WAITS.load(Ordering::SeqCst), 0);
    let large = Room::take(&WAITS, WAITING);
    assert!(large.is_some() && Room::take(&WAITS, 1).is_none());
}
