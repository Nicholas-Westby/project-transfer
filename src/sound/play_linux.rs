//! On Linux, through PulseAudio's simple API, which PipeWire answers too,
//! or else through ALSA itself. Both libraries are loaded when a sound
//! plays, not linked, so the app builds and starts without them and a
//! computer that has neither is only quiet.
//!
//! Both calls wait for the sound to end, so it plays on a thread of its
//! own, one sound at a time.

use super::super::chime::RATE;
use libloading::{Library, Symbol};
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether a sound is playing: another one meanwhile would say nothing new.
static PLAYING: AtomicBool = AtomicBool::new(false);

/// How long a WAV's header is, before its samples.
const HEADER: usize = 44;

pub fn play(wav: &'static [u8]) -> Result<(), String> {
    if PLAYING.swap(true, Ordering::AcqRel) {
        return Ok(());
    }
    let started = std::thread::Builder::new()
        .name("sound".into())
        .spawn(move || {
            if let Err(e) = play_here(wav) {
                tracing::warn!("could not play a sound: {e}");
            }
            PLAYING.store(false, Ordering::Release);
        });
    started.map(drop).map_err(|e| {
        PLAYING.store(false, Ordering::Release);
        format!("could not start the thread that plays it: {e}")
    })
}

/// Plays `wav` on this thread and returns once it ends: through
/// PulseAudio, or else through ALSA.
pub fn play_here(wav: &[u8]) -> Result<(), String> {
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
        let mut problem = (set < 0).then(|| format!("ALSA would not play it (error {set})"));
        let frames = pcm.len() / 2;
        let mut written = 0;
        while problem.is_none() && written < frames {
            let rest = pcm[written * 2..].as_ptr().cast();
            let wrote = writei(device, rest, (frames - written) as c_ulong);
            if wrote >= 0 {
                written += wrote as usize;
            } else if recover(device, wrote as c_int, 1) < 0 {
                problem = Some(format!("ALSA stopped playing (error {wrote})"));
            }
        }
        if problem.is_none() {
            drain(device);
        }
        close(device);
        problem.map_or(Ok(()), Err)
    }
}

/// The function `name` of `lib`, or why it isn't there.
///
/// # Safety
/// `T` must be the type the library's function has.
unsafe fn found<'l, T>(lib: &'l Library, name: &[u8]) -> Result<Symbol<'l, T>, String> {
    // SAFETY: the caller gives the function's type.
    unsafe { lib.get(name) }.map_err(|e| e.to_string())
}
