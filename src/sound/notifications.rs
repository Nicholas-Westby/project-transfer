//! Fixed mono PCM clips. The spoken ones were rendered offline with
//! local-tts (Kokoro af_heart). Each chime has its own soft mallet motif.
use crate::notifications::{Kind, Sound};

pub(super) fn clip(style: Sound, kind: Kind) -> Option<&'static [u8]> {
    Some(match (style, kind) {
        (Sound::Chimes, Kind::Info) => include_bytes!("../../assets/sounds/info-chime.wav"),
        (Sound::Chimes, Kind::Success) => include_bytes!("../../assets/sounds/success-chime.wav"),
        (Sound::Chimes, Kind::Urgent) => include_bytes!("../../assets/sounds/urgent-chime.wav"),
        (Sound::Spoken, Kind::Info) => include_bytes!("../../assets/sounds/info-voice.wav"),
        (Sound::Spoken, Kind::Success) => include_bytes!("../../assets/sounds/success-voice.wav"),
        (Sound::Spoken, Kind::Urgent) => include_bytes!("../../assets/sounds/urgent-voice.wav"),
        (Sound::Silent, _) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::chime::RATE;

    #[test]
    fn every_cue_is_distinct_quiet_and_ready_for_the_native_players() {
        let mut seen = std::collections::HashSet::new();
        for kind in Kind::ALL {
            assert!(clip(Sound::Silent, kind).is_none());
            for style in [Sound::Spoken, Sound::Chimes] {
                let bytes = clip(style, kind).unwrap();
                assert!(seen.insert(bytes));
                assert_eq!(&bytes[..4], b"RIFF");
                assert_eq!(&bytes[8..16], b"WAVEfmt ");
                assert_eq!(&bytes[20..24], &[1, 0, 1, 0]);
                assert_eq!(&bytes[24..28], &RATE.to_le_bytes());
                assert_eq!(&bytes[34..40], b"\x10\x00data");
                assert_eq!(&bytes[40..44], &((bytes.len() - 44) as u32).to_le_bytes());
                let pcm = &bytes[44..];
                assert!(pcm.len() < 4 * RATE as usize);
                let peak = pcm
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&p| i16::from_le_bytes(p).unsigned_abs())
                    .max()
                    .unwrap();
                assert!((3000..=16384).contains(&peak));
            }
        }
    }
}
