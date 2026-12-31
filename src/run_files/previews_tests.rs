use super::*;
use crate::pictures::kind;
use crate::run_files::Excerpt;
use crate::viewer::media::Unshown;
use egui::RawInput;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

struct Window {
    ctx: Context,
    previews: Previews,
    focused: bool,
}

impl Window {
    fn new() -> Window {
        Window::over(Previews::default())
    }

    fn over(previews: Previews) -> Window {
        let w = Window {
            ctx: Context::default(),
            previews,
            focused: true,
        };
        // It has the keyboard before a sheet opens. Were it to come with the
        // first files, they would be read once more for that.
        w.frame(&[]);
        w
    }

    /// A frame with a card for each of `paths` in sight.
    fn frame(&self, paths: &[PathBuf]) -> Vec<Option<Arc<Preview>>> {
        self.frame_by(paths, By::User)
    }

    fn frame_by(&self, paths: &[PathBuf], by: By) -> Vec<Option<Arc<Preview>>> {
        let mut all = Vec::new();
        let input = RawInput {
            focused: self.focused,
            ..Default::default()
        };
        let mut out = self.ctx.run_ui(input, |ui| {
            all = paths
                .iter()
                .map(|p| self.previews.of(ui.ctx(), p, by))
                .collect();
            self.previews.tidy(ui.ctx());
        });
        out.textures_delta.clear();
        all
    }

    /// Frames until each is read.
    fn read(&self, paths: &[PathBuf]) -> Vec<Arc<Preview>> {
        let by = Instant::now() + Duration::from_secs(20);
        loop {
            let all = self.frame(paths);
            if let Some(all) = all.into_iter().collect() {
                return all;
            }
            assert!(Instant::now() < by, "they are never read");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// A frame of a sheet whose cards are all out of sight.
    fn out_of_sight(&self, paths: &[PathBuf]) {
        let mut out = self.ctx.run_ui(RawInput::default(), |ui| {
            for path in paths {
                self.previews.out_of_sight(ui.ctx(), path);
            }
            self.previews.tidy(ui.ctx());
        });
        out.textures_delta.clear();
    }

    fn held(&self) -> usize {
        self.previews.shelf().all.len()
    }

    fn rests(&self) {
        while self.previews.reads() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

fn files(dir: &Path, count: usize) -> Vec<PathBuf> {
    let each = (0..count).map(|n| {
        let path = dir.join(format!("{n}.txt"));
        std::fs::write(&path, format!("file {n}")).unwrap();
        path
    });
    each.collect()
}

fn says(p: &Preview) -> String {
    match &p.look {
        Look::Text(e) => e.text.clone(),
        _ => String::new(),
    }
}

#[test]
fn each_is_read_once_it_shows_and_all_go_with_the_sheet() {
    let dir = tempfile::tempdir().unwrap();
    let all = files(dir.path(), 3);
    let w = Window::new();
    let first = w.read(&all[..2]);
    assert_eq!(says(&first[0]), "file 0");
    assert_eq!(says(&first[1]), "file 1");
    assert_eq!(w.held(), 2, "one that no card asked for was read");
    assert!(Arc::ptr_eq(
        &first[0],
        w.frame(&all[..1])[0].as_ref().unwrap()
    ));
    assert!(w.previews.read_of(&all[1]).is_some());
    w.frame(&[]);
    assert_eq!(w.held(), 0);
    assert!(w.previews.read_of(&all[1]).is_none());
}

/// Such as for a moment while the window is made smaller, or with a long
/// text over them.
#[test]
fn a_sheet_with_no_card_in_sight_keeps_what_was_read() {
    let dir = tempfile::tempdir().unwrap();
    let all = files(dir.path(), 2);
    let w = Window::new();
    let first = w.read(&all);
    for _ in 0..3 {
        w.out_of_sight(&all);
    }
    assert!(Arc::ptr_eq(&first[0], w.frame(&all)[0].as_ref().unwrap()));
    w.frame(&[]);
    assert_eq!(w.held(), 0);
}

#[test]
fn those_out_of_sight_the_longest_make_room() {
    let dir = tempfile::tempdir().unwrap();
    let all = files(dir.path(), KEPT + 6);
    let w = Window::new();
    for few in all.chunks(2) {
        w.read(few);
    }
    w.rests();
    assert!(w.held() <= KEPT + 1, "{} are kept", w.held());
    assert!(w.previews.read_of(&all[0]).is_none());
    assert!(w.previews.read_of(&all[KEPT + 5]).is_some());
}

/// Its user went to change a file that a sheet shows, and comes back.
#[test]
fn they_are_read_again_when_the_window_gets_the_keyboard_back() {
    let dir = tempfile::tempdir().unwrap();
    let all = files(dir.path(), 1);
    let mut w = Window::new();
    let before = w.read(&all);
    std::fs::write(&all[0], "another text").unwrap();
    assert!(Arc::ptr_eq(&before[0], &w.read(&all)[0]));
    w.focused = false;
    w.frame(&all);
    w.focused = true;
    // The old one shows until the new one is here.
    assert!(w.frame(&all)[0].is_some());
    w.rests();
    assert_eq!(says(&w.read(&all)[0]), "another text");
}

#[test]
fn a_sheet_that_closes_while_its_files_are_read_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let all = files(dir.path(), 20);
    let w = Window::new();
    w.frame(&all);
    w.frame(&[]);
    w.rests();
    assert_eq!(w.held(), 0);
    assert_eq!(format!("{:?}", w.previews), "0 previews");
}

/// A video of which there is no still, and `why`.
fn video(why: Why) -> Preview {
    let kind = Some(kind::MP4);
    Preview {
        size: 900,
        look: Look::Nothing(Unshown { kind, why }),
    }
}

/// Stands for its still.
fn shows() -> Preview {
    let text = Excerpt {
        text: "a still".into(),
        lines: Some(1),
        cut: false,
    };
    Preview {
        size: 900,
        look: Look::Text(text),
    }
}

/// On Linux the app itself would read a video that another computer sent,
/// so there its still waits for the click that asks to see it.
#[test]
fn a_file_that_waits_to_be_asked_for_is_read_again_once_it_is() {
    static READ: AtomicUsize = AtomicUsize::new(0);
    let w = Window::over(Previews::made_by(|_, ask| {
        READ.fetch_add(1, Ordering::SeqCst);
        match ask.by {
            By::Other => video(Why::Unasked),
            By::User => shows(),
        }
    }));
    let file = [PathBuf::from("tour.mp4")];
    let why = || {
        w.rests();
        w.frame_by(&file, By::Other)[0].as_ref().map(|p| p.why())
    };
    assert_eq!(why(), None);
    for _ in 0..3 {
        assert_eq!(why(), Some(Some(Why::Unasked)));
    }
    assert_eq!(READ.load(Ordering::SeqCst), 1);
    // What is known of it stays until there is more.
    let before = w.frame_by(&file, By::User)[0].clone().unwrap();
    assert_eq!(*before, video(Why::Unasked));
    for by in [By::User, By::User, By::Other, By::User] {
        w.rests();
        assert_eq!(says(w.frame_by(&file, by)[0].as_ref().unwrap()), "a still");
    }
    assert_eq!(READ.load(Ordering::SeqCst), 2);
}

/// The click can come while the file is still read for the first time.
#[test]
fn a_click_while_a_file_is_read_is_not_lost() {
    static HELD: AtomicBool = AtomicBool::new(true);
    let w = Window::over(Previews::made_by(|_, ask| {
        while HELD.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        match ask.by {
            By::Other => video(Why::Unasked),
            By::User => shows(),
        }
    }));
    let file = [PathBuf::from("tour.mp4")];
    assert!(w.frame_by(&file, By::Other)[0].is_none());
    // Until one of the threads has it.
    while !w.previews.shelf().waiting.is_empty() {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(w.frame_by(&file, By::User)[0].is_none());
    HELD.store(false, Ordering::SeqCst);
    w.rests();
    assert_eq!(says(w.frame(&file)[0].as_ref().unwrap()), "a still");
}

/// The system may have been busy with others.
#[test]
fn a_still_that_took_too_long_is_tried_again_a_few_times() {
    static READ: AtomicUsize = AtomicUsize::new(0);
    let late = |path: &Path, _: Ask| {
        let n = READ.fetch_add(1, Ordering::SeqCst);
        match path.to_str() {
            Some("second.mp4") if n > 0 => shows(),
            _ => video(Why::Late),
        }
    };
    let w = Window::over(Previews::made_by(late));
    let second = [PathBuf::from("second.mp4")];
    w.frame(&second);
    w.rests();
    assert_eq!(says(w.frame(&second)[0].as_ref().unwrap()), "a still");
    assert_eq!(READ.swap(0, Ordering::SeqCst), 2);
    let never = [PathBuf::from("never.mp4")];
    w.frame(&never);
    w.rests();
    assert_eq!(*w.frame(&never)[0].clone().unwrap(), video(Why::NoStill));
    assert_eq!(READ.load(Ordering::SeqCst), usize::from(TRIES));
}

/// What waits for its turn in the system asks whether to go on.
#[test]
fn nobody_wants_what_is_out_of_sight() {
    static READ: AtomicUsize = AtomicUsize::new(0);
    static WANTED: AtomicUsize = AtomicUsize::new(0);
    static HELD: AtomicBool = AtomicBool::new(true);
    let w = Window::over(Previews::made_by(|_, ask| {
        WANTED.fetch_add(usize::from((ask.wanted)()), Ordering::SeqCst);
        READ.fetch_add(1, Ordering::SeqCst);
        while HELD.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        match (ask.wanted)() {
            true => shows(),
            false => video(Why::Late),
        }
    }));
    let [first, next] = ["first.mp4", "next.mp4"].map(|name| [PathBuf::from(name)]);
    w.frame(&first);
    while READ.load(Ordering::SeqCst) == 0 {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(WANTED.load(Ordering::SeqCst), 1);
    // It scrolls away for another. One frame says nothing yet, as it may
    // not be done.
    w.frame(&next);
    w.frame(&next);
    HELD.store(false, Ordering::SeqCst);
    w.rests();
    assert_eq!(says(w.frame(&next)[0].as_ref().unwrap()), "a still");
    assert!(w.previews.read_of(&first[0]).is_none());
    // Its card asks for it again.
    w.frame(&first);
    w.rests();
    assert_eq!(says(w.frame(&first)[0].as_ref().unwrap()), "a still");
}
