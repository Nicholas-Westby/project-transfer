//! On Linux, through PulseAudio's simple API, which PipeWire answers too,
//! or else through ALSA itself. Both libraries are loaded when a sound
//! plays, not linked, so the app builds and starts without them and a
//! computer that has neither is only quiet.

use super::super::chime::RATE;
use super::HEADER;
use libloading::{Library, Symbol};
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::ptr::{null, null_mut};

/// Either library's `drain` waits for the sound to end.
pub fn play(wav: &[u8]) -> Result<(), String> {
    let pcm = wav.get(HEADER..).unwrap_or_default();
    pulse(pcm).or_else(|pulse| alsa(pcm).map_err(|alsa| format!("{pulse}; {alsa}")))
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

fn pulse(pcm: &[u8]) -> Result<(), String> {
    // SAFETY: the library is the system's own; loading it runs nothing of
    // ours, and the functions below are given the types its header has.
    unsafe {
        let lib = Library::new("libpulse-simple.so.0").map_err(|e| format!("PulseAudio: {e}"))?;
        let new: Symbol<PaNew> = found(&lib, b"pa_simple_new\0")?;
        let write: Symbol<PaWrite> = found(&lib, b"pa_simple_write\0")?;
        let drain: Symbol<PaDrain> = found(&lib, b"pa_simple_drain\0")?;
        let free: Symbol<PaFree> = found(&lib, b"pa_simple_free\0")?;
        let spec = SampleSpec {
            format: PA_SAMPLE_S16LE,
            rate: RATE,
            channels: 1,
        };
        let mut error: c_int = 0;
        let stream = new(
            null(),
            c"Project Transfer".as_ptr(),
            PA_STREAM_PLAYBACK,
            null(),
            c"Project Transfer sounds".as_ptr(),
            &spec,
            null(),
            null(),
            &mut error,
        );
        if stream.is_null() {
            return Err(format!("PulseAudio would not play (error {error})"));
        }
        let mut done = write(stream, pcm.as_ptr().cast(), pcm.len(), &mut error);
        if done >= 0 {
            done = drain(stream, &mut error);
        }
        free(stream);
        match done {
            0.. => Ok(()),
            _ => Err(format!("PulseAudio stopped playing (error {error})")),
        }
    }
}

const SND_PCM_STREAM_PLAYBACK: c_int = 0;
const SND_PCM_FORMAT_S16_LE: c_int = 2;
const SND_PCM_ACCESS_RW_INTERLEAVED: c_int = 3;
/// Half a second of room, which no system finds too little.
const LATENCY_US: c_uint = 500_000;

type Open = unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
type SetParams =
    unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
type WriteI = unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long;
type Recover = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;
type Drain = unsafe extern "C" fn(*mut c_void) -> c_int;
type Close = unsafe extern "C" fn(*mut c_void) -> c_int;

fn alsa(pcm: &[u8]) -> Result<(), String> {
    // SAFETY: as for PulseAudio above.
    unsafe {
        let lib = Library::new("libasound.so.2").map_err(|e| format!("ALSA: {e}"))?;
        let open: Symbol<Open> = found(&lib, b"snd_pcm_open\0")?;
        let set_params: Symbol<SetParams> = found(&lib, b"snd_pcm_set_params\0")?;
        let writei: Symbol<WriteI> = found(&lib, b"snd_pcm_writei\0")?;
        let recover: Symbol<Recover> = found(&lib, b"snd_pcm_recover\0")?;
        let drain: Symbol<Drain> = found(&lib, b"snd_pcm_drain\0")?;
        let close: Symbol<Close> = found(&lib, b"snd_pcm_close\0")?;
        let mut device: *mut c_void = null_mut();
        let opened = open(&mut device, c"default".as_ptr(), SND_PCM_STREAM_PLAYBACK, 0);
        if opened < 0 || device.is_null() {
            return Err(format!(
                "ALSA would not open the sound card (error {opened})"
            ));
        }
        let format = SND_PCM_FORMAT_S16_LE;
        let access = SND_PCM_ACCESS_RW_INTERLEAVED;
        let set = set_params(device, format, access, 1, RATE, 1, LATENCY_US);
        let mut result = if set < 0 {
            Err(format!("ALSA would not play it (error {set})"))
        } else {
            write_frames(
                pcm,
                |rest| writei(device, rest.as_ptr().cast(), (rest.len() / 2) as c_ulong),
                |error| recover(device, error, 1) >= 0,
            )
        };
        if result.is_ok() {
            let drained = drain(device);
            if drained < 0 {
                result = Err(format!("ALSA stopped playing (error {drained})"));
            }
        }
        close(device);
        result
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
