//! Through an audio queue, which takes the voice a piece at a time and
//! plays on a thread of its own. It follows the user from one speaker to
//! another, and where there is none it stops asking for more.

use super::feed::{Feed, PIECE};
use super::recording::RATE;
use super::{AHEAD, PATIENCE};
use objc2_audio_toolbox::*;
use objc2_core_audio_types::*;
use std::ffi::c_void;
use std::ptr::{NonNull, null, null_mut};
use std::sync::mpsc::{Receiver, Sender, channel};

/// A buffer the queue has played, for the next piece.
struct Played(AudioQueueBufferRef);

// SAFETY: a buffer belongs to one side at a time, the queue from the call
// that hands it over until `played`, and may be filled on any thread.
unsafe impl Send for Played {}

struct Queue {
    queue: AudioQueueRef,
    /// Where `played` sends to. The queue has its address, so it stays in
    /// place until the queue is gone.
    _played: Box<Sender<Played>>,
}

impl Drop for Queue {
    fn drop(&mut self) {
        // SAFETY: the queue is this one's own, and `true` has the call wait
        // for a `played` under way, so none runs once the sender is gone.
        unsafe { AudioQueueDispose(self.queue, true) };
    }
}

unsafe extern "C-unwind" fn played(
    sender: *mut c_void,
    _queue: AudioQueueRef,
    buffer: AudioQueueBufferRef,
) {
    // SAFETY: `Queue` keeps the sender for as long as the queue runs.
    let sender = unsafe { &*sender.cast::<Sender<Played>>() };
    let _ = sender.send(Played(buffer));
}

fn check(what: &str, status: i32) -> Result<(), String> {
    match status {
        0 => Ok(()),
        error => Err(format!("{what} failed ({error})")),
    }
}

impl Queue {
    fn open() -> Result<(Self, Receiver<Played>), String> {
        let mut format = AudioStreamBasicDescription {
            mSampleRate: RATE as f64,
            mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked,
            mBytesPerPacket: 2,
            mFramesPerPacket: 1,
            mBytesPerFrame: 2,
            mChannelsPerFrame: 1,
            mBitsPerChannel: 16,
            mReserved: 0,
        };
        let (sender, free) = channel();
        let sender = Box::new(sender);
        let mut queue: AudioQueueRef = null_mut();
        // SAFETY: the pointers are to values that live through the call, and
        // `sender` lives until after the queue does. Without a run loop the
        // queue calls `played` on its own thread, which a sender allows.
        let status = unsafe {
            AudioQueueNewOutput(
                NonNull::from(&mut format),
                Some(played),
                (&raw const *sender).cast_mut().cast(),
                None,
                None,
                0,
                NonNull::from(&mut queue),
            )
        };
        check("AudioQueueNewOutput", status)?;
        let queue = Queue {
            queue,
            _played: sender,
        };
        Ok((queue, free))
    }

    fn buffer(&self) -> Result<Played, String> {
        let mut buffer: AudioQueueBufferRef = null_mut();
        // SAFETY: `buffer` lives through the call.
        let status = unsafe {
            AudioQueueAllocateBuffer(self.queue, PIECE as u32 * 2, NonNull::from(&mut buffer))
        };
        check("AudioQueueAllocateBuffer", status).map(|()| Played(buffer))
    }

    fn give(&self, buffer: Played, piece: &[i16]) -> Result<(), String> {
        assert!(piece.len() <= PIECE);
        // SAFETY: the queue is done with the buffer, which has room for
        // `PIECE` samples.
        let status = unsafe {
            let to = (*buffer.0).mAudioData.cast::<i16>().as_ptr();
            to.copy_from_nonoverlapping(piece.as_ptr(), piece.len());
            (*buffer.0).mAudioDataByteSize = size_of_val(piece) as u32;
            AudioQueueEnqueueBuffer(self.queue, buffer.0, 0, null())
        };
        check("AudioQueueEnqueueBuffer", status)
    }
}

pub(super) fn play(feed: &mut Feed) -> Result<(), String> {
    let (queue, free) = Queue::open()?;
    // Started empty, as a speaker that has to wake can take seconds: what
    // it was given before would be heard late, after the tour has moved on.
    // SAFETY: the queue is open, and without a time it starts at once.
    check("AudioQueueStart", unsafe {
        AudioQueueStart(queue.queue, null())
    })?;
    let played = |feed: &mut Feed| {
        let buffer = free.recv_timeout(PATIENCE);
        let buffer = buffer.map_err(|_| "The speaker stopped taking sound")?;
        feed.playing(PIECE);
        Ok::<_, String>(buffer)
    };
    let mut held = 0;
    loop {
        let buffer = if held < AHEAD {
            held += 1;
            queue.buffer()?
        } else {
            played(feed)?
        };
        let Some(piece) = feed.next() else { break };
        queue.give(buffer, piece)?;
    }
    // All but the one that found nothing left to take.
    for _ in 1..held {
        played(feed)?;
    }
    Ok(())
}
