use super::*;
use egui::Color32;

fn plain(size: [usize; 2]) -> Picture {
    Picture::still(kind::MP4, ColorImage::filled(size, Color32::WHITE))
}

#[test]
fn a_still_says_what_it_is_of_and_is_never_the_same_as_another() {
    let video = plain([640, 360]);
    assert_eq!(video.facts(), "MP4 video");
    assert_eq!(video.sides(), [640, 360]);
    assert!(!video.whole() && !video.see_through);
    assert!(!video.same_as(&video));
    assert_eq!(
        video.sized(Some([1920, 1080])).facts(),
        "1920 × 1080 MP4 video"
    );
    let huge = plain([LONGEST + 1, 2]);
    assert_eq!(huge.pixels.largest().width(), LONGEST);
}
