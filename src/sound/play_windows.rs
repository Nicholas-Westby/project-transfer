//! On Windows, through the system's PlaySound, which reads the WAV from
//! memory.

use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};

pub fn play(wav: &[u8]) -> Result<(), String> {
    // SND_SYNC: the call returns once the sound has ended.
    // SND_NODEFAULT: a sound that can't play stays quiet rather than
    // playing the system's own, which would say something else.
    let flags = SND_MEMORY | SND_SYNC | SND_NODEFAULT;
    // SAFETY: with SND_MEMORY the first argument is the WAV in memory, and
    // with SND_SYNC it is read only during the call.
    let played = unsafe { PlaySoundW(wav.as_ptr().cast(), std::ptr::null_mut(), flags) };
    match played {
        0 => Err("Windows did not play the sound".into()),
        _ => Ok(()),
    }
}
