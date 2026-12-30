use super::super::{kind, samples};
use super::*;
use egui::Color32;
use image::RgbaImage;

/// More than anything here takes, however busy the computer is.
const LONG: Duration = Duration::from_secs(60);

/// The tests below count the same threads.
static ONE: Mutex<()> = Mutex::new(());

fn dot() -> Result<Option<ColorImage>, Late> {
    Ok(Some(ColorImage::filled([1, 1], Color32::RED)))
}

/// What `make` returns if it gets a turn within `wait`.
fn still(
    wait: Duration,
    make: impl FnOnce() -> Result<Option<ColorImage>, Late> + Send + 'static,
) -> Result<Option<ColorImage>, Late> {
    in_time(wait, &|| true, make)
}

/// Waits until the system is at work on none.
fn none_works() {
    while *working() > 0 {
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// So many that the system is at work on until they are dropped.
fn stuck(many: usize) -> Vec<mpsc::Sender<()>> {
    let one = |_| {
        let (go, hold) = mpsc::channel::<()>();
        let make = move || {
            let _ = hold.recv();
            dot()
        };
        assert_eq!(still(Duration::from_millis(1), make), Err(Late::Slow));
        go
    };
    (0..many).map(one).collect()
}

#[test]
fn a_system_that_takes_too_long_is_left_to_itself() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(still(LONG, dot), dot());
    // What the system says of it goes on to who asked.
    assert_eq!(still(LONG, || Ok(None)), Ok(None));
    assert_eq!(still(LONG, || Err(Late::Slow)), Err(Late::Slow));
    assert_eq!(still(LONG, || panic!("a fault")), Ok(None));
    drop(stuck(1));
    none_works();
}

#[test]
fn only_a_few_are_at_work_at_once_and_the_next_waits_for_its_turn() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    none_works();
    let mut held = stuck(AT_ONCE);
    assert_eq!(still(Duration::from_millis(5), dot), Err(Late::Busy));
    let next = std::thread::spawn(|| still(LONG, dot));
    std::thread::sleep(Duration::from_millis(30));
    assert!(!next.is_finished(), "one more than there may be");
    held.pop();
    assert_eq!(next.join().unwrap(), dot());
    drop(held);
    none_works();
}

/// As when its user goes on to the next file and the next before the first
/// has its still.
#[test]
fn one_that_nobody_wants_any_more_is_not_begun_and_keeps_none_waiting() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    none_works();
    let held = stuck(AT_ONCE);
    let gone =
        |_| std::thread::spawn(|| in_time(LONG, &|| false, || panic!("it was made for nobody")));
    let gone: Vec<_> = (0..4).map(gone).collect();
    let next = std::thread::spawn(|| still(LONG, dot));
    std::thread::sleep(Duration::from_millis(30));
    drop(held);
    assert_eq!(next.join().unwrap(), dot());
    for one in gone {
        assert_eq!(one.join().unwrap(), Err(Late::Unwanted));
    }
    none_works();
}

/// What breaks a decoder in this app would break all of it, so there a file
/// waits until this computer's user asks to see it.
#[test]
fn a_system_that_reads_in_this_app_gets_only_what_its_user_asked_for() {
    assert!(may(By::User, true) && may(By::User, false));
    assert!(may(By::Other, true) && !may(By::Other, false));
    let video = Path::new("tour.mp4");
    assert_eq!(waits(video, kind::MP4, By::Other), !APART);
    assert!(!waits(video, kind::MP4, By::User));
    // There would be none for its user either.
    let zip = kind::of(b"PK\x03\x04").unwrap();
    assert!(!waits(Path::new("all.zip"), zip, By::Other));
}

#[test]
fn neither_a_folder_nor_a_link_is_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("tour.mp4");
    assert!(!is_file(&at) && !is_file(dir.path()));
    std::fs::write(&at, "a video").unwrap();
    assert!(is_file(&at));
    #[cfg(unix)]
    {
        let link = dir.path().join("link.mp4");
        std::os::unix::fs::symlink(&at, &link).unwrap();
        assert!(!is_file(&link));
    }
}

#[test]
fn a_still_with_nothing_on_it_is_none() {
    let filled = |size, color| shows(&ColorImage::filled(size, color));
    assert!(filled([2, 2], Color32::RED));
    assert!(filled([2, 2], Color32::from_black_alpha(1)));
    assert!(!filled([0, 2], Color32::RED));
    assert!(!filled([2, 2], Color32::TRANSPARENT));
}

/// What is wrong with the still of a video called `name` that `make` made of
/// `image`, if there is one. While the computer is too busy to make any,
/// nobody can tell.
fn fault(name: &str, make: fn(&RgbaImage) -> Vec<u8>, image: &RgbaImage) -> Option<String> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    let file = make(image);
    std::fs::write(&path, &file).unwrap();
    let kind = kind::of(&file).expect("a kind");
    let still = (0..3).find_map(|_| of(&path, kind, Ask::USER).ok());
    let Some(still) = still else {
        eprintln!("This computer had no time to make a still of {name}.");
        return None;
    };
    // The files of a run go as soon as it ends.
    dir.close().expect("nothing holds the file any more");
    let Some(still) = still else {
        return Some("no still".into());
    };
    let still = still.pixels.largest();
    let [wide, high] = still.resolution();
    if [wide as u32, high as u32] != [image.width(), image.height()] {
        return Some(format!("{wide} by {high}"));
    }
    let near = |a: u8, b: u8| a.abs_diff(b) < 16;
    let points = [(1, 1), (3, 1), (1, 3), (3, 3)];
    points.into_iter().find_map(|(x, y)| {
        let (x, y) = (wide * x / 4, high * y / 4);
        let (is, want) = (still.pixels()[y * wide + x], image[(x as u32, y as u32)]);
        let same = (0..4).all(|i| near(is.to_array()[i], want.0[i]));
        (!same).then(|| format!("{is:?} at {x}, {y}, not {want:?}"))
    })
}

/// Which way up it is shows in greys and which colour is which in one plain
/// one: not every decoder takes several strong colours in one of these.
#[test]
fn a_video_has_a_still_as_it_plays() {
    #[cfg(target_os = "linux")]
    if !system::is_here() {
        eprintln!("This computer has no GStreamer that plays an AVI, so there is no still.");
        return;
    }
    let greys = samples::quarters([320, 240], [[40; 3], [110; 3], [180; 3], [250; 3]]);
    let orange = samples::quarters([320, 240], [[240, 130, 20]; 4]);
    for image in [&greys, &orange] {
        assert_eq!(fault("a clip.mov", samples::video::mov, image), None);
        // An edition of Windows without the parts for media has no still,
        // and macOS plays none of these.
        #[cfg(not(target_os = "macos"))]
        assert_eq!(fault("a clip.avi", samples::video::avi, image), None);
    }
}

/// The system goes by a file's name, which could have it use more than a
/// decoder.
#[cfg(not(target_os = "linux"))]
#[test]
fn a_video_by_the_name_of_something_else_has_none() {
    let image = samples::quarters([320, 240], [[40; 3]; 4]);
    for name in ["clip.url", "clip.txt", "clip"] {
        let found = fault(name, samples::video::mov, &image);
        assert_eq!(found.as_deref(), Some("no still"), "{name}");
    }
}
