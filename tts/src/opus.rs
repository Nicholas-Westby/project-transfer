//! The app keeps its recordings as Ogg Opus, a fifth the size of a WAV.
//! The file says how many samples to leave out at either end, so that each
//! word stays where its caption has it.

use crate::audio::RATE;
use anyhow::{Result, ensure};
use opus_pure::{
    Application, MAX_PACKET_BYTES, MAX_PACKET_SAMPLES, OggOpusReader, OggOpusWriter, OpusEncoder,
    OpusHead, RateControl, Trim,
};

/// Bits a second, on average. Models that predict how people rate a voice, on
/// a scale of 5, take 0.04 off at 64,000 and 0.01 at this rate, where what
/// packing adds is 20 dB under what the voice itself masks.
const BITRATE: i32 = 96_000;
/// 20 ms, the usual length of a packet.
const FRAME: usize = RATE / 50;

pub fn encode(samples: &[f32]) -> Result<Vec<u8>> {
    let mut encoder = OpusEncoder::new(RATE as i32, 1, Application::Audio)?;
    encoder.bitrate_bps = BITRATE;
    encoder.complexity = 10;
    // Silence between sentences leaves its share to the words.
    encoder.rate_control = RateControl::Vbr;
    let head = OpusHead::for_encoder(&encoder, RATE as u32);
    let lead = usize::from(head.pre_skip);
    let mut writer = OggOpusWriter::new(Vec::new(), head)?;
    let mut packet = vec![0; MAX_PACKET_BYTES];
    // The encoder is `lead` behind its input, counted at 48 kHz, so silence
    // pushes the end of the voice out of it. The last packet then says where
    // the recording ends, which is in the middle of what it holds.
    let ticks = 48_000 / RATE;
    let blocks = (samples.len() + lead.div_ceil(ticks)).div_ceil(FRAME);
    let end = (lead + samples.len() * ticks) as i64;
    for i in 0..blocks {
        let mut block = [0.; FRAME];
        let voice = samples.chunks(FRAME).nth(i).unwrap_or_default();
        block[..voice.len()].copy_from_slice(voice);
        let n = encoder.encode(&block, FRAME, &mut packet)?;
        if i + 1 < blocks {
            writer.write_packet(&packet[..n])?;
        } else {
            let left = u32::try_from(end - writer.granule())?;
            writer.write_packet_with_duration(&packet[..n], left)?;
        }
    }
    Ok(writer.finish()?)
}

pub fn decode(file: &[u8]) -> Result<Vec<f32>> {
    let mut reader = OggOpusReader::new(file)?;
    let mut decoder = reader.head().decoder(RATE as i32)?;
    let mut trim = Trim::new(reader.head(), RATE as i32, 1)?;
    let mut block = vec![0.; MAX_PACKET_SAMPLES];
    let mut samples = Vec::new();
    let mut whole = false;
    for packet in reader.packets() {
        let packet = packet?;
        whole = packet.end_of_stream;
        let n = decoder.decode(&packet.data, MAX_PACKET_SAMPLES, &mut block)?;
        samples.extend_from_slice(trim.keep(&packet, &block[..n]));
    }
    ensure!(whole, "The recording breaks off before its end");
    Ok(samples)
}

#[test]
fn a_recording_keeps_its_length_and_its_words_their_place() -> Result<()> {
    // A beep of 300 Hz in the middle of a second and a bit of silence.
    let mut samples = vec![0.; RATE + 1234];
    let beep = RATE / 2..RATE / 2 + RATE / 10;
    for (i, x) in samples[beep.clone()].iter_mut().enumerate() {
        let turn = std::f32::consts::TAU * 300. / RATE as f32;
        *x = (i as f32 * turn).sin() * 0.3;
    }
    let file = encode(&samples)?;
    assert!(file.len() < samples.len() / 4);
    let back = decode(&file)?;
    assert_eq!(back.len(), samples.len());
    let off = samples.iter().zip(&back).map(|(a, b)| (a - b).abs());
    assert!(off.fold(0., f32::max) < 0.03);
    assert!(
        back[..beep.start - RATE / 50]
            .iter()
            .all(|x| x.abs() < 0.003)
    );
    assert!(decode(&file[..file.len() - 40]).is_err());
    Ok(())
}
