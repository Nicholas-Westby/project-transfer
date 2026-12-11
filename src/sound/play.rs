//! Playing a WAV file held in memory, each system in its own way and in
//! this process. A sound that can't play is logged and left at that: it
//! is never worth an error in the window.

#[cfg(target_os = "linux")]
#[path = "play_linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "play_mac.rs"]
mod system;
#[cfg(windows)]
#[path = "play_windows.rs"]
mod system;

/// Starts `wav` playing and returns without waiting for it to end.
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
    use super::system;

    /// For a person to hear, where one listens: no other test makes a
    /// sound. Run it alone with `cargo test --lib out_loud -- --ignored`.
    #[test]
    #[ignore = "plays the proposal chime out loud through this computer's speakers"]
    fn the_chime_plays_out_loud_through_this_computers_own_player() {
        // Linux's player waits for the sound to end on a thread of its
        // own and only logs a failure there, so it is asked here instead.
        #[cfg(target_os = "linux")]
        system::play_here(chime::wav()).expect("the system's player refused the chime");
        #[cfg(not(target_os = "linux"))]
        {
            system::play(chime::wav()).expect("the system's player refused the chime");
            // The player goes on alone, and the process ending would cut
            // the chime off.
            let end = chime::SECONDS + 0.65;
            std::thread::sleep(std::time::Duration::from_secs_f32(end));
        }
    }
}
