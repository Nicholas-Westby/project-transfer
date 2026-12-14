//! On macOS, through AppKit's NSSound, which reads the WAV from memory
//! and plays it on its own.

use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_app_kit::NSSound;
use objc2_foundation::NSData;
use std::cell::RefCell;

thread_local! {
    /// The sound last started. A sound let go of may stop mid-way, and a
    /// speaker that was asleep ends it late, so it is kept until the next
    /// one.
    static PLAYING: RefCell<Option<Retained<NSSound>>> = const { RefCell::new(None) };
}

pub fn play(wav: &'static [u8]) -> Result<(), String> {
    let data = NSData::with_bytes(wav);
    let sound =
        NSSound::initWithData(NSSound::alloc(), &data).ok_or("AppKit could not read the sound")?;
    if !sound.play() {
        return Err("AppKit did not start the sound".into());
    }
    PLAYING.with(|playing| *playing.borrow_mut() = Some(sound));
    // Its length says when it ends: NSSound's `isPlaying` goes on saying
    // yes on a thread without a run loop, such as this one.
    std::thread::sleep(super::length(wav));
    Ok(())
}
