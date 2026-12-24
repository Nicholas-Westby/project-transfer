//! Through a waveOut device of our own, so that the end of a tour can't
//! stop an alert. It takes the voice a piece at a time.

use super::feed::{Feed, PIECE};
use super::recording::RATE;
use super::{AHEAD, PATIENCE};
use std::time::{Duration, Instant};
use std::{ptr, thread};
use windows_sys::Win32::Media::Audio::*;
use windows_sys::Win32::Media::{MAXERRORLENGTH, MMTIME, TIME_SAMPLES};
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};

/// One piece and what Windows notes about it. Neither may move or change
/// while Windows has them, so they are only ever reached by pointer.
struct Block {
    header: WAVEHDR,
    samples: [i16; PIECE],
}

struct Device {
    handle: HWAVEOUT,
    blocks: Vec<*mut Block>,
}

/// The number alone says little in a log.
fn check(what: &str, code: u32) -> Result<(), String> {
    if code == 0 {
        return Ok(());
    }
    let mut text = [0; MAXERRORLENGTH as usize];
    // SAFETY: Windows writes no more than it is told there is room for.
    unsafe { waveOutGetErrorTextW(code, text.as_mut_ptr(), MAXERRORLENGTH) };
    let text = String::from_utf16_lossy(&text);
    let text = text.trim_end_matches('\0').trim();
    Err(format!("{what} failed ({code}: {text})"))
}

/// Asks until it is so. No driver may hold up the clips after this one.
fn wait(until: Instant, mut so: impl FnMut() -> Result<bool, String>) -> Result<(), String> {
    while !so()? {
        if Instant::now() >= until {
            return Err("The speaker stopped taking sound".into());
        }
        thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

impl Device {
    fn open() -> Result<Self, String> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: RATE as u32,
            nAvgBytesPerSec: (RATE * 2) as u32,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut handle = ptr::null_mut();
        // SAFETY: both pointers are to values that live through the call,
        // and there is no callback.
        let code = unsafe { waveOutOpen(&mut handle, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
        check("waveOutOpen", code)?;
        let block = || Block {
            header: WAVEHDR::default(),
            samples: [0; PIECE],
        };
        Ok(Self {
            handle,
            blocks: (0..AHEAD)
                .map(|_| Box::into_raw(Box::new(block())))
                .collect(),
        })
    }

    /// Whether Windows has let go of `block`, which it has at once where it
    /// never had it.
    fn back(&self, block: *mut Block) -> Result<bool, String> {
        // SAFETY: a block is freed only after this said that it is back.
        let code = unsafe {
            let header = &raw mut (*block).header;
            waveOutUnprepareHeader(self.handle, header, size_of::<WAVEHDR>() as u32)
        };
        match code {
            WAVERR_STILLPLAYING => Ok(false),
            code => check("waveOutUnprepareHeader", code).map(|()| true),
        }
    }

    /// How many samples have come out, which is up to a tenth of a second
    /// after Windows took them and a little after their block is back. None
    /// from a device that doesn't count.
    fn heard(&self) -> Option<usize> {
        let mut time = MMTIME {
            wType: TIME_SAMPLES,
            ..Default::default()
        };
        // SAFETY: `time` lives through the call and has the size given, and
        // `wType` says that the count of samples is the one filled in.
        unsafe {
            let code = waveOutGetPosition(self.handle, &mut time, size_of::<MMTIME>() as u32);
            (code == 0 && time.wType == TIME_SAMPLES).then_some(time.u.sample as usize)
        }
    }

    /// Only for a block that is `back`.
    fn give(&self, block: *mut Block, piece: &[i16]) -> Result<(), String> {
        assert!(piece.len() <= PIECE);
        // SAFETY: Windows is done with the block. Its samples have room for
        // the piece, and it stays in place until it is back again.
        unsafe {
            let size = size_of::<WAVEHDR>() as u32;
            let samples = (&raw mut (*block).samples).cast::<i16>();
            samples.copy_from_nonoverlapping(piece.as_ptr(), piece.len());
            let header = &raw mut (*block).header;
            *header = WAVEHDR {
                lpData: samples.cast(),
                dwBufferLength: size_of_val(piece) as u32,
                ..Default::default()
            };
            check(
                "waveOutPrepareHeader",
                waveOutPrepareHeader(self.handle, header, size),
            )?;
            check("waveOutWrite", waveOutWrite(self.handle, header, size))
        }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: the handle is this one's own. The call has Windows let go
        // of every block, without which the device wouldn't close.
        unsafe { waveOutReset(self.handle) };
        let until = Instant::now() + Duration::from_secs(1);
        for &block in &self.blocks {
            // One that a broken driver keeps all the same is never freed, as
            // the driver may still read it.
            if wait(until, || self.back(block)).is_ok() {
                // SAFETY: the block came from a box, and nobody else has it.
                drop(unsafe { Box::from_raw(block) });
            }
        }
        // SAFETY: as above. Nothing uses the handle after this.
        unsafe { waveOutClose(self.handle) };
    }
}

/// While a build keeps every core busy, this thread's turn would come after
/// the speaker ran dry. It does next to nothing, so it may go first.
fn go_first() {
    // SAFETY: the call is about this thread alone. The voice also plays
    // without it, so whether it worked doesn't matter.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
}

pub(super) fn play(feed: &mut Feed) -> Result<(), String> {
    go_first();
    let device = Device::open()?;
    let played = |block, feed: &mut Feed| {
        wait(Instant::now() + PATIENCE, || {
            if let Some(heard @ 1..) = device.heard() {
                // More than it has been given is a driver that miscounts.
                feed.playing(heard.min(AHEAD * PIECE));
            }
            device.back(block)
        })
    };
    let mut given = 0;
    // The next of them is always the one Windows has had the longest.
    for &block in device.blocks.iter().cycle() {
        played(block, feed)?;
        if given >= AHEAD * PIECE {
            // By now it was heard, also from a device that doesn't count.
            feed.playing(PIECE);
        }
        let Some(piece) = feed.next() else { break };
        device.give(block, piece)?;
        given += piece.len();
    }
    for &block in &device.blocks {
        played(block, feed)?;
    }
    // A device that closes drops what is still on its way, and a voice cut
    // off as it falls silent clicks.
    let out = || device.heard().is_none_or(|heard| heard + PIECE >= given);
    let _ = wait(Instant::now() + Duration::from_millis(200), || Ok(out()));
    Ok(())
}
