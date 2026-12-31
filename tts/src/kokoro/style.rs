//! The voice file is a zip archive of NumPy arrays. Read just the two
//! voices the guide uses, accumulating their weighted average as we go.

use anyhow::{Context, Result, ensure};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

const ROWS: usize = 510;
const WIDTH: usize = 256;
const PROSODY: usize = WIDTH / 2;
const AXES: usize = 4;
const DIRECTIONS: &[u8; AXES * ROWS * PROSODY * 2] = include_bytes!("../../data/sliders.f16");

pub(super) fn teacher(path: &Path) -> Result<Vec<[f32; WIDTH]>> {
    let mut voices = zip::ZipArchive::new(BufReader::new(File::open(path)?))?;
    let mut rows = vec![[0.; WIDTH]; ROWS];
    for (name, weight) in [("af_heart.npy", 0.75), ("af_bella.npy", 0.25)] {
        let file = voices.by_name(name)?;
        add(file, &mut rows, weight).with_context(|| format!("Reading {name}"))?;
    }
    for (i, row) in rows.iter_mut().enumerate() {
        adjust(i, row);
    }
    Ok(rows)
}

fn add(mut file: impl Read, rows: &mut [[f32; WIDTH]], weight: f64) -> Result<()> {
    // All voices in the pinned archive use NumPy v1, little-endian
    // float32, in order of input length.
    let mut prefix = [0; 10];
    file.read_exact(&mut prefix)?;
    ensure!(
        prefix.starts_with(b"\x93NUMPY\x01\0"),
        "Expected a NumPy v1 voice"
    );
    let mut header = vec![0; u16::from_le_bytes([prefix[8], prefix[9]]) as usize];
    file.read_exact(&mut header)?;
    let desc = std::str::from_utf8(&header)?;
    ensure!(
        desc.contains("'descr': '<f4'")
            && desc.contains("'fortran_order': False")
            && desc.contains("'shape': (510, 1, 256)"),
        "Unexpected Kokoro voice layout"
    );
    let mut bytes = [0; WIDTH * 4];
    for row in rows {
        file.read_exact(&mut bytes)?;
        for (value, raw) in row.iter_mut().zip(bytes.as_chunks::<4>().0) {
            let v = f32::from_le_bytes(*raw);
            ensure!(v.is_finite(), "Invalid value in voice data");
            *value = (f64::from(*value) + f64::from(v) * weight) as f32;
        }
    }
    ensure!(file.read(&mut [0])? == 0, "Unexpected extra voice data");
    Ok(())
}

fn adjust(i: usize, row: &mut [f32; WIDTH]) {
    // The second half of each style row controls delivery independently
    // of timbre. Each direction has a vector for every input length. A pace
    // below zero is slower by breaks in the middle of phrases, as in "Type
    // in Search … commands", so it is `runtime::SPEED` that slows the voice.
    let steps = [-0.45, 1.1, 0.5, -1.]; // pitch, range, pace, final fall
    let directions = DIRECTIONS.as_chunks::<2>().0;
    for (axis, step) in steps.into_iter().enumerate() {
        let at = (axis * ROWS + i) * PROSODY;
        for (value, raw) in row[PROSODY..].iter_mut().zip(&directions[at..]) {
            let direction = half::f16::from_le_bytes(*raw).to_f64();
            *value = (f64::from(*value) + step * direction) as f32;
        }
    }
}
