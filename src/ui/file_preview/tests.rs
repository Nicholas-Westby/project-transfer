use super::opened::SHORT;
use super::words::{cut, facts, rest};
use super::*;
use crate::net::FilePart;
use crate::pictures::samples::{quarters, stored};
use crate::pictures::{MAX_PIXELS, Picture, kind};
use crate::run_files::Excerpt;
use crate::ui::scroll;
use crate::viewer::media::Unshown;
use egui::{Color32, ColorImage, ScrollArea};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use image::ImageFormat;

fn preview(bytes: &[u8]) -> Preview {
    let part = FilePart {
        size: bytes.len() as u64,
        mtime_ms: 0,
        bytes: bytes.to_vec(),
    };
    Preview::of_part(part, MAX_PIXELS)
}

fn known(bytes: &[u8]) -> Known {
    Known::Here(preview(bytes).into())
}

fn said(known: Known, size: Option<u64>, place: Option<&str>) -> String {
    facts(&Card {
        name: "a file",
        of: "Notes",
        size,
        place,
        path: None,
        known,
    })
}

#[test]
fn a_card_says_what_its_file_is_and_how_large() {
    let png = quarters([64, 32], [[90; 3]; 4]);
    let png = stored(&png, ImageFormat::Png);
    let long = format!("64 × 32 PNG · {} bytes · in shots", png.len());
    assert_eq!(said(known(&png), Some(9), Some("in shots")), long);
    assert_eq!(
        said(known(b"one\ntwo\n"), None, None),
        "Text, 2 lines · 8 bytes"
    );
    assert_eq!(said(known(b"one"), None, None), "Text, 1 line · 3 bytes");
    assert_eq!(said(known(b""), Some(0), None), "Empty · 0 bytes");
    let zip = known(b"PK\x03\x04\x14\0\0\0\0\0");
    assert_eq!(
        said(zip, None, None),
        "ZIP archive, can't be shown here · 10 bytes"
    );
    let data = known(b"\x01\0\x02\0");
    assert_eq!(said(data, None, None), "Can't be shown here · 4 bytes");
    let half = known(&png[..60]);
    assert_eq!(
        said(half, None, None),
        "PNG, damaged or incomplete · 60 bytes"
    );
    // What is known before it is read, and all there is where it isn't.
    assert_eq!(said(Known::Soon, Some(2_000), None), "2.0 KB");
    assert_eq!(said(Known::Nothing, None, Some("in shots")), "in shots");
    let gone = Preview {
        size: 0,
        look: Look::Failed("it isn't there.".into()),
    };
    assert_eq!(
        said(Known::Here(gone.into()), Some(7), None),
        "Can't be shown: it isn't there · 7 bytes"
    );
}

/// On Linux it is this app that would read a video, so one that another
/// computer sent waits for the click that asks to see it. What shows then
/// comes into view, as it would have done with the click.
#[test]
fn a_video_that_waits_to_be_asked_for_has_a_button_that_does() {
    let previews = Previews::made_by(|_, ask| {
        let still = ColorImage::filled([320, 180], Color32::RED);
        let look = match ask.by {
            By::User => Look::Picture(Picture::still(kind::MP4, still).into()),
            By::Other => Look::Nothing(Unshown {
                kind: Some(kind::MP4),
                why: Why::Unasked,
            }),
        };
        Preview { size: 900, look }
    });
    let all = previews.clone();
    let mut h = Harness::builder()
        .with_context_setup(crate::ui::theme::install)
        .with_size(vec2(600.0, 320.0))
        .build_ui_state(
            move |ui, opened: &mut Opened| {
                scroll::show(ui, ScrollArea::vertical(), |ui| {
                    ui.add_space(200.0);
                    let theirs = (Path::new("tour.mp4"), By::Other);
                    let file = Card {
                        name: "tour.mp4",
                        of: "Report",
                        size: Some(900),
                        place: None,
                        path: None,
                        known: Known::of(ui, &previews, theirs, 0, opened),
                    };
                    card(ui, 0, &file, opened);
                });
            },
            Opened::default(),
        );
    let until_read = |h: &mut Harness<Opened>| {
        while all.reads() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        h.run();
    };
    until_read(&mut h);
    h.get_by_label("MP4 video · 900 bytes");
    h.get_by_label("View tour.mp4 for Report").click();
    h.run();
    until_read(&mut h);
    let still = h.get_by_label("tour.mp4, a still from an MP4 video");
    assert!(still.rect().bottom() < 320.0, "{:?}", still.rect());
    let hide = h.get_by_label("Hide tour.mp4 for Report");
    assert!(hide.rect().top() > 0.0, "{:?}", hide.rect());
}

/// Nothing moves under somebody who went on meanwhile.
#[test]
fn what_is_read_after_its_user_went_on_moves_nothing() {
    let ctx = egui::Context::default();
    let mut opened = Opened::default();
    let mut frame = |events: Vec<egui::Event>, (opens, read)| {
        let mut comes = false;
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| comes = opened.comes(ui, 2, opens, read));
        out.textures_delta.clear();
        comes
    };
    let tab = egui::Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    assert!(frame(Vec::new(), (true, true)));
    assert!(!frame(Vec::new(), (false, true)));
    assert!(frame(Vec::new(), (false, false)));
    assert!(!frame(Vec::new(), (false, false)));
    assert!(frame(Vec::new(), (true, true)));
    assert!(!frame(vec![tab], (false, true)));
    assert!(!frame(Vec::new(), (false, false)));
}

fn of(text: &str, lines: Option<usize>, cut: bool) -> Excerpt {
    Excerpt {
        text: text.into(),
        lines,
        cut,
    }
}

#[test]
fn the_button_for_the_rest_of_a_text_says_how_much_there_will_be() {
    let long = "line\n".repeat(1_999) + "line";
    let first = &long[..999];
    assert_eq!(
        rest(&of(&long, Some(2_000), false), first),
        "Show all 2,000 lines"
    );
    let cut = of(&long, Some(4_000), true);
    assert_eq!(rest(&cut, first), "Show the first 2,000 lines");
    // One long line, of which the start shows.
    let wide = "wide ".repeat(8_000);
    let first = &wide[..16_000];
    assert_eq!(
        rest(&of(&wide, Some(1), false), first),
        "Show the whole text"
    );
    assert_eq!(
        rest(&of(&wide, None, true), first),
        "Show the first 40.0 KB"
    );
}

#[test]
fn a_text_that_shows_in_part_says_how_much() {
    assert_eq!(cut(&of("a\nb", Some(2), false)), None);
    let some = cut(&of("a\nb", Some(4_000), true)).unwrap();
    assert_eq!(some, "Only the first 2 of 4,000 lines show here.");
    // Nobody read on to count them, or its last line is what is cut.
    let most = "Only its first 3 bytes show here.";
    for lines in [None, Some(2)] {
        assert_eq!(cut(&of("a\nb", lines, true)).unwrap(), most);
    }
}

#[test]
fn a_file_off_the_list_takes_only_its_own_place_along() {
    let mut opened = Opened::default();
    for n in [0, 2, 3] {
        opened.turn(n, true);
    }
    opened.whole.insert(3);
    opened.removed(2);
    assert_eq!(
        (&opened.files, &opened.whole),
        (&[0, 2].into(), &[2].into())
    );
    opened.removed(1);
    assert_eq!(
        (&opened.files, &opened.whole),
        (&[0, 1].into(), &[1].into())
    );
    // Hidden and shown again, it starts anew.
    opened.turn(1, false);
    opened.turn(1, true);
    assert_eq!((&opened.files, opened.whole.len()), (&[0, 1].into(), 0));
}

#[test]
fn only_a_short_text_that_is_alone_opens_by_itself_and_once() {
    let opens = |known: Known| {
        let mut opened = Opened::default();
        opened.alone(&known);
        !opened.files.is_empty()
    };
    assert!(opens(known(b"rm -rf ./old\n./publish.sh\n")));
    assert!(!opens(known(b" \n\n")), "it opened with nothing to read");
    assert!(!opens(known("a line\n".repeat(SHORT + 1).as_bytes())));
    assert!(!opens(known("long ".repeat(200).as_bytes())));
    let png = stored(&quarters([64, 32], [[90; 3]; 4]), ImageFormat::Png);
    assert!(!opens(known(&png)));
    assert!(!opens(Known::Nothing) && !opens(Known::Soon));

    let mut opened = Opened::default();
    // It waits for it, and leaves it closed once its user closed it.
    opened.alone(&Known::Soon);
    opened.alone(&known(b"ready"));
    assert_eq!(opened.files, [0].into());
    opened.files.clear();
    opened.alone(&known(b"ready"));
    assert!(opened.files.is_empty());
}
