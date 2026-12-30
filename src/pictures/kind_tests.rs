use super::*;

fn padded(start: &[u8]) -> Vec<u8> {
    let mut all = start.to_vec();
    all.resize(600, 0);
    all
}

fn name(start: &[u8]) -> Option<&'static str> {
    of(&padded(start)).map(|k| k.name)
}

#[test]
fn pictures_are_told_by_their_first_bytes() {
    assert_eq!(name(b"\x89PNG\r\n\x1a\n"), Some("PNG"));
    assert_eq!(name(&[0xff, 0xd8, 0xff, 0xe0]), Some("JPEG"));
    assert_eq!(name(b"GIF89a"), Some("GIF"));
    assert_eq!(name(b"RIFF\x10\0\0\0WEBPVP8 "), Some("WebP"));
    assert_eq!(name(b"BM"), Some("BMP"));
    assert_eq!(name(&[0, 0, 1, 0, 1, 0]), Some("icon"));
    assert_eq!(name(b"II*\0"), Some("TIFF"));
    assert_eq!(name(b"MM\0*"), Some("TIFF"));
    assert_eq!(name(b"\0\0\0\x18ftypheic"), Some("HEIC"));
    assert_eq!(name(b"\0\0\0\x18ftypavif"), Some("AVIF"));
}

#[test]
fn videos_are_told_from_sounds_in_the_same_wrapping() {
    assert_eq!(name(b"\0\0\0\x18ftypisom"), Some("MP4 video"));
    assert_eq!(name(b"\0\0\0\x18ftypM4A "), Some("recording"));
    assert_eq!(name(b"\0\0\0\x14ftypqt  "), Some("QuickTime video"));
    assert_eq!(name(b"\0\0\x10\0moov"), Some("QuickTime video"));
    assert_eq!(name(b"RIFF\x10\0\0\0AVI LIST"), Some("AVI video"));
    assert_eq!(name(b"RIFF\x10\0\0\0WAVEfmt "), Some("recording"));
    let ebml = b"\x1a\x45\xdf\xa3\x9f\x42\x86\x81\x01\x42\x82\x84";
    assert_eq!(name(&[&ebml[..], b"webm"].concat()), Some("WebM video"));
    assert_eq!(
        name(&[&ebml[..], b"matroska"].concat()),
        Some("Matroska video")
    );
    assert_eq!(
        name(b"OggS\0\x02\0\0\0\0\0\0\0\0\x80theora"),
        Some("Ogg video")
    );
    assert_eq!(
        name(b"OggS\0\x02\0\0\0\0\0\0\0\0\x01vorbis"),
        Some("recording")
    );
    let mut packets = vec![0; 600];
    (packets[0], packets[188], packets[376]) = (0x47, 0x47, 0x47);
    assert_eq!(of(&packets), Some(MPEG));
}

#[test]
fn what_cannot_show_still_has_a_name() {
    assert_eq!(name(b"PK\x03\x04\x14\0"), Some("ZIP archive"));
    let office = b"PK\x03\x04\x14\0\x06\0\x08\0\0\0!\0[Content_Types].xml";
    assert_eq!(name(office), Some("Office document"));
    assert_eq!(name(b"MZ\x90\0"), Some("program"));
    assert_eq!(
        name(&[0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 0x34]),
        Some("Java class")
    );
    assert_eq!(name(&[0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 2]), Some("program"));
    assert_eq!(name(b"SQLite format 3\0"), Some("SQLite database"));
    assert_eq!(name(b"%PDF-1.7\n%\xe2\xe3"), Some("PDF"));
}

/// A file of another computer can be anything, down to nothing.
#[test]
fn short_and_unknown_files_are_no_kind() {
    assert_eq!(of(b""), None);
    assert_eq!(of(b"\0"), None);
    assert_eq!(of(b"Seeds\0"), None);
    assert_eq!(of(&[0xca, 0xfe, 0xba, 0xbe]), None);
    assert_eq!(of(b"RIFF"), None);
    assert_eq!(of(b"\0\0\0\x18ftyp"), None);
}

/// A system that goes by a file's name has something else read the ones it
/// isn't the name of: a page of text, or a link to another computer.
#[test]
fn a_file_is_called_as_one_of_its_kind_or_it_is_not() {
    let is = |kind: Kind, name: &str| kind.is_in_the_name_of(Path::new(name));
    for (kind, name) in [
        (MP4, "tour.mp4"),
        (MP4, "TOUR.MOV"),
        (MOV, "a b/tour.v2.qt"),
        (WEBM, "tour.mkv"),
        (TIFF, "IMG_0012.NEF"),
        (HEIC, ".hidden.heic"),
        (PDF, "paper.pdf"),
    ] {
        assert!(is(kind, name), "{name}");
    }
    for (kind, name) in [
        (MP4, "wrong.txt"),
        (MP4, "tour.mp4.url"),
        (MP4, "tour.mp4."),
        (MP4, "tour.pdf"),
        (MP4, "tour"),
        (MP4, ".mp4"),
        (PDF, "paper.html"),
        (ZIP, "all.zip"),
    ] {
        assert!(!is(kind, name), "{name}");
    }
}

/// The two that the tests of stills make.
#[test]
fn the_videos_made_for_the_tests_are_told_too() {
    use super::super::samples::{quarters, video};
    let image = quarters([32, 32], [[90; 3]; 4]);
    assert_eq!(of(&video::avi(&image)), Some(AVI));
    assert_eq!(of(&video::mov(&image)), Some(MOV));
}
