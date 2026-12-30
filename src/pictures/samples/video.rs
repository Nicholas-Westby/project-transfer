//! Short videos for the tests: each of their frames is the same JPEG, in
//! the simplest file of its kind that a system plays.

use super::stored;
use image::{ImageFormat, RgbaImage};

/// How many frames there are, and how many of them make a second.
const FRAMES: u32 = 30;
const RATE: u32 = 10;

fn le(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn be(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// Three seconds of `image` as an AVI, which Windows and Linux play.
pub fn avi(image: &RgbaImage) -> Vec<u8> {
    let part = |name: &[u8], body: &[u8]| {
        let mut all = [name, &le(&[body.len() as u32]), body].concat();
        all.resize(all.len().next_multiple_of(2), 0);
        all
    };
    let list = |name: &[u8], kind: &[u8], body: &[u8]| part(name, &[kind, body].concat());
    let (wide, high) = image.dimensions();
    let frame = stored(image, ImageFormat::Jpeg);
    let long = frame.len() as u32;
    let codec = u32::from_le_bytes(*b"MJPG");
    let video = u32::from_le_bytes(*b"vids");
    let has_index = 0x10;
    let main = [
        1_000_000 / RATE,
        long * RATE,
        0,
        has_index,
        FRAMES,
        0,
        1,
        long,
        wide,
        high,
        0,
        0,
        0,
        0,
    ];
    let whole = wide | high << 16;
    let stream = [
        video, codec, 0, 0, 0, 1, RATE, 0, FRAMES, long, !0, 0, 0, whole,
    ];
    let format = [
        40,
        wide,
        high,
        1 | 24 << 16,
        codec,
        wide * high * 3,
        0,
        0,
        0,
        0,
    ];
    let stream = [part(b"strh", &le(&stream)), part(b"strf", &le(&format))].concat();
    let head = [part(b"avih", &le(&main)), list(b"LIST", b"strl", &stream)].concat();
    let one = part(b"00dc", &frame);
    let key = 0x10;
    let place = |n: u32| {
        [
            u32::from_le_bytes(*b"00dc"),
            key,
            4 + n * one.len() as u32,
            long,
        ]
    };
    let index: Vec<u32> = (0..FRAMES).flat_map(place).collect();
    let body = [
        list(b"LIST", b"hdrl", &head),
        list(b"LIST", b"movi", &one.repeat(FRAMES as usize)),
        part(b"idx1", &le(&index)),
    ];
    list(b"RIFF", b"AVI ", &body.concat())
}

/// The same as a QuickTime file, which macOS and Linux play.
pub fn mov(image: &RgbaImage) -> Vec<u8> {
    let atom = |name: &[u8], body: &[&[u8]]| {
        let body = body.concat();
        [&be(&[body.len() as u32 + 8]), name, &body].concat()
    };
    let (wide, high) = image.dimensions();
    let frame = stored(image, ImageFormat::Jpeg);
    let long = FRAMES;
    let same = [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000];
    let mvhd = [
        &be(&[0, 0, 0, RATE, long, 0x1_0000, 0x0100_0000, 0, 0])[..],
        &be(&same),
        &be(&[0, 0, 0, 0, 0, 0, 2]),
    ];
    let tkhd = [
        &be(&[7, 0, 0, 1, 0, long, 0, 0, 0, 0])[..],
        &be(&same),
        &be(&[wide << 16, high << 16]),
    ];
    let mdhd = be(&[0, 0, 0, RATE, long, 0]);
    let handler =
        |kind: &[u8], what: &[u8]| atom(b"hdlr", &[&be(&[0]), kind, what, &be(&[0, 0, 0]), &[0]]);
    let entry = [
        &be(&[86])[..],
        b"jpeg",
        &[0, 0, 0, 0, 0, 0, 0, 1],
        &be(&[0, 0, 0, 512, wide << 16 | high, 0x48_0000, 0x48_0000, 0]),
        &[0, 1],
        &[0; 32],
        &[0, 24, 255, 255],
    ];
    let start = atom(b"ftyp", &[b"qt  ", &be(&[0x200]), b"qt  "]);
    let table = [
        atom(b"stsd", &[&be(&[0, 1]), &entry.concat()]),
        atom(b"stts", &[&be(&[0, 1, FRAMES, 1])]),
        atom(b"stsc", &[&be(&[0, 1, 1, FRAMES, 1])]),
        atom(b"stsz", &[&be(&[0, frame.len() as u32, FRAMES])]),
        atom(b"stco", &[&be(&[0, 1, start.len() as u32 + 8])]),
    ];
    let here = atom(b"dref", &[&be(&[0, 1, 12]), b"url ", &be(&[1])]);
    let info = [
        atom(b"vmhd", &[&be(&[1, 0, 0])]),
        handler(b"dhlr", b"url "),
        atom(b"dinf", &[&here]),
        atom(b"stbl", &[&table.concat()]),
    ];
    let media = [
        atom(b"mdhd", &[&mdhd]),
        handler(b"mhlr", b"vide"),
        atom(b"minf", &[&info.concat()]),
    ];
    let track = [atom(b"tkhd", &tkhd), atom(b"mdia", &[&media.concat()])];
    let movie = [atom(b"mvhd", &mvhd), atom(b"trak", &[&track.concat()])];
    let frames = frame.repeat(FRAMES as usize);
    [
        start,
        atom(b"mdat", &[&frames]),
        atom(b"moov", &[&movie.concat()]),
    ]
    .concat()
}
