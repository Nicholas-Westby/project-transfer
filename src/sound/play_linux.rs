//! On Linux, through PulseAudio's simple API, which PipeWire answers too,
//! or else through ALSA itself. Both libraries are loaded when a sound
//! plays, not linked, so the app builds and starts without them and a
//! computer that has neither is only quiet.

use super::super::chime::RATE;
use super::HEADER;
use crate::narration::{Feed, RATE as SPEECH};
use libloading::{Library, Symbol};
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::ptr::{null, null_mut};

/// One sound on its way through either library.
trait Card {
    fn write(&mut self, pcm: &[u8]) -> Result<(), String>;
    /// Waits for what was written to end.
    fn drain(&mut self) -> Result<(), String>;
}

pub fn play(wav: &[u8]) -> Result<(), String> {
    let pcm = wav.get(HEADER..).unwrap_or_default();
    let through = |mut card: Box<dyn Card>| {
        card.write(pcm)?;
        card.drain()
    };
    Pulse::open(RATE, None).and_then(through).or_else(|pulse| {
        let played = Alsa::open(RATE, 500_000).and_then(through);
        played.map_err(|alsa| format!("{pulse}; {alsa}"))
    })
}

/// Keeps less than a tenth of a second ahead of Pause and Mute.
pub(crate) fn speech(feed: &mut Feed) -> Result<(), String> {
    let rate = SPEECH as u32;
    let mut card = Pulse::open(rate, Some(rate * 2 / 15))
        .or_else(|pulse| Alsa::open(rate, 80_000).map_err(|alsa| format!("{pulse}; {alsa}")))?;
    while let Some(piece) = feed.next() {
        let bytes: Vec<u8> = piece.iter().flat_map(|x| x.to_le_bytes()).collect();
        card.write(&bytes)?;
        feed.playing(0);
    }
    card.drain()
}

/// `pa_sample_spec`.
#[repr(C)]
struct SampleSpec {
    format: c_int,
    rate: u32,
    channels: u8,
}

const PA_SAMPLE_S16LE: c_int = 3;
const PA_STREAM_PLAYBACK: c_int = 1;

type PaNew = unsafe extern "C" fn(
    *const c_char,
    *const c_char,
    c_int,
    *const c_char,
    *const c_char,
    *const SampleSpec,
    *const c_void,
    *const c_void,
    *mut c_int,
) -> *mut c_void;
type PaWrite = unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_int) -> c_int;
type PaDrain = unsafe extern "C" fn(*mut c_void, *mut c_int) -> c_int;
type PaFree = unsafe extern "C" fn(*mut c_void);

struct Pulse {
    lib: Library,
    /// Open until `drop`, before the library goes.
    stream: *mut c_void,
}

impl Pulse {
    /// The server holds `ahead` bytes of the sound, or as many as it likes.
    fn open(rate: u32, ahead: Option<u32>) -> Result<Box<dyn Card>, String> {
        let spec = SampleSpec {
            format: PA_SAMPLE_S16LE,
            rate,
            channels: 1,
        };
        // The five fields of pa_buffer_attr are byte counts, and u32::MAX
        // picks the default.
        let attr = ahead.map(|bytes| [u32::MAX, bytes, u32::MAX, u32::MAX, u32::MAX]);
        let mut error: c_int = 0;
        // SAFETY: the library is the system's own; loading it runs nothing of
        // ours, and its functions are given the types its header has.
        unsafe {
            let lib =
                Library::new("libpulse-simple.so.0").map_err(|e| format!("PulseAudio: {e}"))?;
            let stream = found::<PaNew>(&lib, b"pa_simple_new\0")?(
                null(),
                c"Project Transfer".as_ptr(),
                PA_STREAM_PLAYBACK,
                null(),
                c"Project Transfer sounds".as_ptr(),
                &spec,
                null(),
                attr.as_ref().map_or(null(), |a| a.as_ptr().cast()),
                &mut error,
            );
            if stream.is_null() {
                return Err(format!("PulseAudio would not play (error {error})"));
            }
            Ok(Box::new(Pulse { lib, stream }))
        }
    }
}

impl Card for Pulse {
    fn write(&mut self, pcm: &[u8]) -> Result<(), String> {
        let mut error: c_int = 0;
        // SAFETY: as in `open`, and the stream is open until `drop`.
        let done = unsafe {
            let write = found::<PaWrite>(&self.lib, b"pa_simple_write\0")?;
            write(self.stream, pcm.as_ptr().cast(), pcm.len(), &mut error)
        };
        match done {
            0.. => Ok(()),
            _ => Err(format!("PulseAudio stopped playing (error {error})")),
        }
    }

    fn drain(&mut self) -> Result<(), String> {
        let mut error: c_int = 0;
        // SAFETY: as in `write`.
        let done = unsafe {
            let drain = found::<PaDrain>(&self.lib, b"pa_simple_drain\0")?;
            drain(self.stream, &mut error)
        };
        match done {
            0.. => Ok(()),
            _ => Err(format!("PulseAudio stopped playing (error {error})")),
        }
    }
}

impl Drop for Pulse {
    fn drop(&mut self) {
        // SAFETY: as in `write`, and nothing uses the stream after this.
        unsafe {
            if let Ok(free) = found::<PaFree>(&self.lib, b"pa_simple_free\0") {
                free(self.stream);
            }
        }
    }
}

const SND_PCM_STREAM_PLAYBACK: c_int = 0;
const SND_PCM_FORMAT_S16_LE: c_int = 2;
const SND_PCM_ACCESS_RW_INTERLEAVED: c_int = 3;

type Open = unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
type SetParams =
    unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
type WriteI = unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long;
type Recover = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;
type Drain = unsafe extern "C" fn(*mut c_void) -> c_int;
type Close = unsafe extern "C" fn(*mut c_void) -> c_int;

struct Alsa {
    lib: Library,
    /// Open until `drop`, before the library goes.
    device: *mut c_void,
}

impl Alsa {
    /// The card holds `latency` microseconds of the sound.
    fn open(rate: u32, latency: c_uint) -> Result<Box<dyn Card>, String> {
        // SAFETY: as for PulseAudio above.
        unsafe {
            let lib = Library::new("libasound.so.2").map_err(|e| format!("ALSA: {e}"))?;
            let mut device: *mut c_void = null_mut();
            let open = found::<Open>(&lib, b"snd_pcm_open\0")?;
            let opened = open(&mut device, c"default".as_ptr(), SND_PCM_STREAM_PLAYBACK, 0);
            if opened < 0 || device.is_null() {
                return Err(format!(
                    "ALSA would not open the sound card (error {opened})"
                ));
            }
            // From here on `drop` closes the device.
            let card = Alsa { lib, device };
            let set = found::<SetParams>(&card.lib, b"snd_pcm_set_params\0")?(
                device,
                SND_PCM_FORMAT_S16_LE,
                SND_PCM_ACCESS_RW_INTERLEAVED,
                1,
                rate,
                1,
                latency,
            );
            match set {
                0.. => Ok(Box::new(card)),
                _ => Err(format!("ALSA would not play it (error {set})")),
            }
        }
    }
}

impl Card for Alsa {
    fn write(&mut self, pcm: &[u8]) -> Result<(), String> {
        // SAFETY: as in `open`, and the device is open until `drop`.
        unsafe {
            let writei = found::<WriteI>(&self.lib, b"snd_pcm_writei\0")?;
            let recover = found::<Recover>(&self.lib, b"snd_pcm_recover\0")?;
            write_frames(
                pcm,
                |rest| {
                    let frames = (rest.len() / 2) as c_ulong;
                    writei(self.device, rest.as_ptr().cast(), frames)
                },
                |error| recover(self.device, error, 1) >= 0,
            )
        }
    }

    fn drain(&mut self) -> Result<(), String> {
        // SAFETY: as in `write`.
        let drained = unsafe { found::<Drain>(&self.lib, b"snd_pcm_drain\0")?(self.device) };
        match drained {
            0.. => Ok(()),
            _ => Err(format!("ALSA stopped playing (error {drained})")),
        }
    }
}

impl Drop for Alsa {
    fn drop(&mut self) {
        // SAFETY: as in `write`, and nothing uses the device after this.
        unsafe {
            if let Ok(close) = found::<Close>(&self.lib, b"snd_pcm_close\0") {
                close(self.device);
            }
        }
    }
}

/// Each mono frame takes two bytes. Allow recovery after an underrun,
/// but a stuck device mustn't hold up all the sounds waiting behind it.
fn write_frames(
    mut pcm: &[u8],
    mut write: impl FnMut(&[u8]) -> c_long,
    mut recover: impl FnMut(c_int) -> bool,
) -> Result<(), String> {
    let mut retried = false;
    while pcm.len() >= 2 {
        let n = write(pcm);
        if n > 0 && n as usize <= pcm.len() / 2 {
            pcm = &pcm[n as usize * 2..];
            retried = false;
        } else if n < 0 && !retried && recover(n as c_int) {
            retried = true;
        } else {
            return Err(format!("ALSA stopped playing (wrote {n} frames)"));
        }
    }
    Ok(())
}

/// The function `name` of `lib`, or why it isn't there.
///
/// # Safety
/// `T` must be the type the library's function has.
unsafe fn found<'l, T>(lib: &'l Library, name: &[u8]) -> Result<Symbol<'l, T>, String> {
    // SAFETY: the caller gives the function's type.
    unsafe { lib.get(name) }.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_that_makes_no_progress_gives_way_to_the_next_sound() {
        for n in [0, -32] {
            let mut tries = 0;
            let result = write_frames(
                &[0, 0],
                |_| {
                    tries += 1;
                    assert!(tries <= 2);
                    n
                },
                |_| true,
            );
            assert!(result.is_err());
        }
    }

    #[test]
    fn partial_writes_resume_at_the_right_frame_after_recovery() {
        let mut writes = [-32, 1, -32, 2].into_iter();
        let mut left = Vec::new();
        write_frames(
            &[1, 0, 2, 0, 3, 0],
            |rest| {
                left.push(rest[0]);
                writes.next().unwrap()
            },
            |code| code == -32,
        )
        .unwrap();
        assert_eq!(left, [1, 1, 2, 2]);
    }
}
