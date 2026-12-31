//! A recording is an Ogg Opus file, a fifth the size of a WAV.
//! Decoded at 48 kHz, the rate of most speakers and of Opus itself, it
//! leaves the system nothing to convert.

use opus_pure::{MAX_PACKET_SAMPLES, OggOpusReader, Result, Trim};

pub(crate) const RATE: usize = 48_000;

/// The sample that is due after `s` seconds. Seconds come back from an f32 a
/// little off, and cut short they would leave a sample to say at the very end
/// of some recordings.
pub(super) fn at(s: f32) -> usize {
    (s * RATE as f32).round() as usize
}

/// How many samples `opus` holds, told by its pages alone.
pub(super) fn length(opus: &[u8]) -> Result<usize> {
    let mut reader = OggOpusReader::new(opus)?;
    let lead = i64::from(reader.head().pre_skip);
    let mut end = lead;
    for packet in reader.packets() {
        end = packet?.page_granule;
    }
    Ok((end - lead).max(0) as usize)
}

/// Every sample, and none of what the encoder put before and after them,
/// so that a word is where the caption has it.
pub(super) fn samples(opus: &[u8]) -> Result<Vec<i16>> {
    let mut reader = OggOpusReader::new(opus)?;
    let mut decoder = reader.head().decoder(RATE as i32)?;
    let mut trim = Trim::new(reader.head(), RATE as i32, 1)?;
    let mut block = vec![0; MAX_PACKET_SAMPLES];
    let mut out = Vec::new();
    for packet in reader.packets() {
        let packet = packet?;
        let n = decoder.decode_s16(&packet.data, MAX_PACKET_SAMPLES, &mut block)?;
        out.extend_from_slice(trim.keep(&packet, &block[..n]));
    }
    Ok(out)
}
