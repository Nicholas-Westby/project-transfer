//! On Windows, through the system's PlaySound, which reads the WAV from
//! memory. It reads it while it plays, after the call returns, so the
//! bytes are ones that last as long as the program.

use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

pub fn play(wav: &'static [u8]) -> Result<(), String> {
    // SND_NODEFAULT: a sound that can't play stays quiet rather than
    // playing the system's own, which would say something else.
    let flags = SND_MEMORY | SND_ASYNC | SND_NODEFAULT;
    // SAFETY: with SND_MEMORY the first argument is the WAV in memory, and
    // it is 'static, so it outlives the sound.
    let played = unsafe { PlaySoundW(wav.as_ptr().cast(), std::ptr::null_mut(), flags) };
    match played {
        0 => Err("Windows did not play the sound".into()),
        _ => Ok(()),
    }
}
