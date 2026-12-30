//! What a file is, told by how it starts and never by its name: a name can
//! say anything, and the file may come from another computer.

use image::ImageFormat;
use std::path::Path;

/// What there is to show of a file of some kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// A picture this app reads itself.
    Picture,
    /// One it leaves to the system.
    Foreign,
    Video,
    /// Pages, of which the first can show.
    Document,
    /// Nothing to look at.
    Other,
}

/// A kind of file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    /// As beside a size: "PNG", "MP4 video".
    pub name: &'static str,
    /// As in a sentence: "a PNG picture".
    pub is: &'static str,
    pub sort: Sort,
    /// What the names of such files end in. None are listed for what has
    /// nothing to look at.
    endings: Endings,
}

impl Kind {
    /// Whether the file at `path` is called as one of its kind. A system
    /// that goes by names would have something else read it otherwise.
    pub fn is_in_the_name_of(self, path: &Path) -> bool {
        let ending = path.extension().and_then(|e| e.to_str());
        ending.is_some_and(|e| {
            self.endings
                .iter()
                .any(|known| e.eq_ignore_ascii_case(known))
        })
    }
}

type Endings = &'static [&'static str];

const fn kind(name: &'static str, is: &'static str, sort: Sort, endings: Endings) -> Kind {
    Kind {
        name,
        is,
        sort,
        endings,
    }
}

const fn picture(name: &'static str, is: &'static str, endings: Endings) -> Kind {
    kind(name, is, Sort::Picture, endings)
}

const fn foreign(name: &'static str, is: &'static str, endings: Endings) -> Kind {
    kind(name, is, Sort::Foreign, endings)
}

const fn video(name: &'static str, is: &'static str, endings: Endings) -> Kind {
    kind(name, is, Sort::Video, endings)
}

const fn other(name: &'static str, is: &'static str) -> Kind {
    kind(name, is, Sort::Other, &[])
}

pub const PNG: Kind = picture("PNG", "a PNG picture", &["png"]);
pub const JPEG: Kind = picture("JPEG", "a JPEG picture", &["jpg", "jpeg", "jpe"]);
const GIF: Kind = picture("GIF", "a GIF picture", &["gif"]);
const WEBP: Kind = picture("WebP", "a WebP picture", &["webp"]);
const BMP: Kind = picture("BMP", "a BMP picture", &["bmp"]);
const ICON: Kind = picture("icon", "an icon", &["ico"]);
const TIFF: Kind = picture("TIFF", "a TIFF picture", TIFFS);

const HEIC: Kind = foreign("HEIC", "a HEIC picture", HEIFS);
const AVIF: Kind = foreign("AVIF", "an AVIF picture", HEIFS);
const JXL: Kind = foreign("JPEG XL", "a JPEG XL picture", &["jxl"]);
const RAW: Kind = foreign("camera raw", "a camera's raw picture", RAWS);
const PSD: Kind = foreign("Photoshop", "a Photoshop picture", &["psd", "psb"]);
const EXR: Kind = foreign("OpenEXR", "an OpenEXR picture", &["exr"]);

pub const MP4: Kind = video("MP4 video", "an MP4 video", BOXES);
const MOV: Kind = video("QuickTime video", "a QuickTime video", BOXES);
const MKV: Kind = video("Matroska video", "a Matroska video", MATROSKAS);
const WEBM: Kind = video("WebM video", "a WebM video", MATROSKAS);
const AVI: Kind = video("AVI video", "an AVI video", &["avi", "divx"]);
const WMV: Kind = video(
    "Windows Media video",
    "a Windows Media video",
    &["wmv", "asf"],
);
const FLV: Kind = video("Flash video", "a Flash video", &["flv"]);
const MPEG: Kind = video("MPEG video", "an MPEG video", MPEGS);
const OGV: Kind = video("Ogg video", "an Ogg video", &["ogv"]);

const PDF: Kind = kind("PDF", "a PDF document", Sort::Document, &["pdf"]);

const SOUND: Kind = other("recording", "a sound recording");
const ZIP: Kind = other("ZIP archive", "a ZIP archive");
const OFFICE: Kind = other("Office document", "an Office document");
const ARCHIVE: Kind = other("archive", "a compressed archive");
const PROGRAM: Kind = other("program", "a program or library");
const JAVA: Kind = other("Java class", "a compiled Java class");
const WASM: Kind = other("WebAssembly", "a WebAssembly module");
const DATABASE: Kind = other("SQLite database", "a SQLite database");
const FONT: Kind = other("font", "a font");

/// Kinds that are built alike share their endings, as one is often called
/// by the other's.
const BOXES: Endings = &["mp4", "m4v", "mov", "qt", "3gp", "3g2", "f4v"];
const HEIFS: Endings = &["heic", "heif", "hif", "avif"];
const MATROSKAS: Endings = &["mkv", "webm"];
const MPEGS: Endings = &[
    "mpg", "mpeg", "mpe", "m1v", "m2v", "vob", "ts", "mts", "m2ts",
];
const RAWS: Endings = &["cr3", "crw", "orf", "rw2", "raf"];
/// Most cameras' raw pictures are TIFF files with a name of their own.
const TIFFS: Endings = &[
    "tif", "tiff", "cr2", "nef", "nrw", "arw", "sr2", "dng", "orf", "rw2", "pef", "srw",
];

/// What starts at the first byte, and is all there is to tell by.
const STARTS: [(&[u8], Kind); 34] = [
    (b"8BPS", PSD),
    (&[0x76, 0x2f, 0x31, 0x01], EXR),
    (&[0xff, 0x0a], JXL),
    (b"\0\0\0\x0cJXL \r\n\x87\n", JXL),
    (b"IIRO", RAW),
    (b"IIU\0", RAW),
    (b"FUJIFILMCCD-RAW", RAW),
    (b"0&\xb2\x75\x8e\x66\xcf\x11", WMV),
    (b"FLV\x01", FLV),
    (&[0, 0, 1, 0xba], MPEG),
    (&[0, 0, 1, 0xb3], MPEG),
    (b"%PDF-", PDF),
    (b"ID3", SOUND),
    (&[0xff, 0xfb], SOUND),
    (&[0xff, 0xf3], SOUND),
    (b"fLaC", SOUND),
    (b"MThd", SOUND),
    (&[0x1f, 0x8b], ARCHIVE),
    (b"BZh", ARCHIVE),
    (b"\xfd7zXZ\0", ARCHIVE),
    (&[0x28, 0xb5, 0x2f, 0xfd], ARCHIVE),
    (b"7z\xbc\xaf\x27\x1c", ARCHIVE),
    (b"Rar!\x1a\x07", ARCHIVE),
    (b"MZ", PROGRAM),
    (b"\x7fELF", PROGRAM),
    (&[0xcf, 0xfa, 0xed, 0xfe], PROGRAM),
    (&[0xfe, 0xed, 0xfa, 0xcf], PROGRAM),
    (b"\0asm", WASM),
    (b"SQLite format 3\0", DATABASE),
    (b"wOFF", FONT),
    (b"wOF2", FONT),
    (b"OTTO", FONT),
    (b"ttcf", FONT),
    (&[0, 1, 0, 0], FONT),
];

/// What the file that starts with `bytes` is. None where it is no kind this
/// app has a word for. A text is none either: read it as one first, since
/// a few of these start in plain letters.
pub fn of(bytes: &[u8]) -> Option<Kind> {
    if let Some((k, _)) = read_here(bytes) {
        return Some(k);
    }
    let known = STARTS.iter().find(|(start, _)| bytes.starts_with(start));
    boxed(bytes)
        .or_else(|| riff(bytes))
        .or_else(|| matroska(bytes))
        .or_else(|| ogg(bytes))
        .or_else(|| zip(bytes))
        .or_else(|| class_or_program(bytes))
        .or_else(|| stream(bytes))
        .or_else(|| known.map(|(_, k)| *k))
}

/// The pictures this app reads itself, and what reads each.
pub(super) fn read_here(bytes: &[u8]) -> Option<(Kind, ImageFormat)> {
    let format = image::guess_format(bytes).ok()?;
    let kind = match format {
        ImageFormat::Png => PNG,
        ImageFormat::Jpeg => JPEG,
        ImageFormat::Gif => GIF,
        ImageFormat::WebP => WEBP,
        ImageFormat::Bmp => BMP,
        ImageFormat::Ico => ICON,
        ImageFormat::Tiff => TIFF,
        _ => return None,
    };
    Some((kind, format))
}

/// Files made of boxes, whose first says what is in the others.
fn boxed(bytes: &[u8]) -> Option<Kind> {
    let what = bytes.get(4..8)?;
    if what != b"ftyp" {
        // As QuickTime wrote them before it had that box.
        let old: [&[u8]; 5] = [b"moov", b"mdat", b"wide", b"skip", b"pnot"];
        return old.contains(&what).then_some(MOV);
    }
    Some(match bytes.get(8..12)? {
        b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" | b"mif1" | b"msf1" => HEIC,
        b"avif" | b"avis" => AVIF,
        b"crx " => RAW,
        b"qt  " => MOV,
        b"M4A " | b"M4B " | b"M4P " => SOUND,
        _ => MP4,
    })
}

fn riff(bytes: &[u8]) -> Option<Kind> {
    if !bytes.starts_with(b"RIFF") {
        return None;
    }
    match bytes.get(8..12)? {
        b"AVI " => Some(AVI),
        b"WAVE" => Some(SOUND),
        _ => None,
    }
}

fn matroska(bytes: &[u8]) -> Option<Kind> {
    if !bytes.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        return None;
    }
    Some(match has(bytes, 64, b"webm") {
        true => WEBM,
        false => MKV,
    })
}

fn ogg(bytes: &[u8]) -> Option<Kind> {
    if !bytes.starts_with(b"OggS") {
        return None;
    }
    Some(match has(bytes, 256, b"theora") {
        true => OGV,
        false => SOUND,
    })
}

fn zip(bytes: &[u8]) -> Option<Kind> {
    if !bytes.starts_with(b"PK\x03\x04") {
        return None;
    }
    let office: [&[u8]; 5] = [
        b"[Content_Types].xml",
        b"word/",
        b"xl/",
        b"ppt/",
        b"opendocument",
    ];
    let office = office.iter().any(|part| has(bytes, 2_048, part));
    Some(if office { OFFICE } else { ZIP })
}

/// Java and macOS start a file the same way. What follows is the version of
/// the one, from 45 on, and how many programs are in the other.
fn class_or_program(bytes: &[u8]) -> Option<Kind> {
    if !bytes.starts_with(&[0xca, 0xfe, 0xba, 0xbe]) {
        return None;
    }
    let next = u32::from_be_bytes(bytes.get(4..8)?.try_into().ok()?);
    Some(if next & 0xffff >= 45 { JAVA } else { PROGRAM })
}

/// A video as it is broadcast: packets of 188 bytes, each of which starts
/// with the same one.
fn stream(bytes: &[u8]) -> Option<Kind> {
    let starts = [0, 188, 376].map(|at| bytes.get(at));
    (starts == [Some(&0x47); 3]).then_some(MPEG)
}

/// Whether `part` is in the first `within` bytes.
fn has(bytes: &[u8], within: usize, part: &[u8]) -> bool {
    let start = &bytes[..bytes.len().min(within)];
    start.windows(part.len()).any(|w| w == part)
}

#[cfg(test)]
#[path = "kind_tests.rs"]
mod tests;
