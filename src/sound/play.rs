//! Playing a WAV file held in memory, each system in its own way and in
//! this process. Each way returns once the sound has ended, which is when
//! the next may start. A sound that can't play is logged and left at that:
//! it is never worth an error in the window.

#[cfg(target_os = "linux")]
#[path = "play_linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "play_mac.rs"]
mod system;
#[cfg(windows)]
#[path = "play_windows.rs"]
mod system;

#[cfg(target_os = "linux")]
pub(crate) use system::speech;

/// How long the header of the app's WAV files is, before the samples.
#[cfg(any(test, target_os = "linux", target_os = "macos"))]
const HEADER: usize = 44;

/// How long `wav` lasts, with its one channel of 16-bit samples.
#[cfg(any(test, target_os = "macos"))]
pub(super) fn length(wav: &[u8]) -> std::time::Duration {
    let samples = wav.len().saturating_sub(HEADER) / 2;
    std::time::Duration::from_secs_f64(samples as f64 / f64::from(super::chime::RATE))
}

/// Plays `wav` and returns once it has ended.
pub fn wav(wav: &'static [u8]) {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    if let Err(e) = system::play(wav) {
        tracing::warn!("could not play a sound: {e}");
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    let _ = wav;
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos", windows)))]
mod tests {
    use super::super::chime;
    use super::{length, system};

    /// For a person to hear, where one listens: no other test makes a
    /// sound. Run it alone with `cargo test --lib out_loud -- --ignored`.
    #[test]
    #[ignore = "plays the chime out loud through this computer's speakers"]
    fn the_chime_plays_out_loud_through_this_computers_own_player() {
        let started = std::time::Instant::now();
        system::play(chime::wav()).expect("the system's player refused the chime");
        // Back any sooner, and the next sound would play over this one.
        let (took, lasts) = (started.elapsed(), length(chime::wav()));
        assert!(took >= lasts * 9 / 10, "{took:?} for a sound of {lasts:?}");
    }
}
