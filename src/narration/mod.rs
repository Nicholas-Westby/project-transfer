//! The tours' recordings and word times, independent of the window and of
//! the notification queue. Only the installed window opts into sound.

mod feed;
#[cfg(target_os = "macos")]
mod mac;
mod recording;
mod tempo;
#[cfg(windows)]
mod windows;

pub(crate) use feed::Feed;
#[cfg(target_os = "linux")]
pub(crate) use recording::RATE;

#[cfg(target_os = "linux")]
use crate::sound::speech as system;
#[cfg(target_os = "macos")]
use mac::play as system;
#[cfg(windows)]
use windows::play as system;

use serde::Deserialize;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak, mpsc};
use std::time::Instant;

/// How many pieces a player keeps ahead of the speaker. A tenth of a second
/// is soon over when someone presses Pause, and long enough for a computer
/// that is busy.
#[cfg(any(target_os = "macos", windows))]
const AHEAD: usize = 5;
/// How long a speaker may take nothing before it counts as gone.
#[cfg(any(target_os = "macos", windows))]
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(2);

#[derive(Deserialize)]
pub(crate) struct Word {
    pub w: String,
    pub s: f32,
    pub e: f32,
}

#[derive(Deserialize)]
pub(crate) struct Caption {
    pub script: String,
    pub words: Vec<Word>,
}

pub(crate) struct Clip {
    opus: &'static [u8],
    seconds: f32,
    pub caption: Caption,
}

impl Clip {
    /// `opus` is a recording and `json` its caption, as `cargo tts install`
    /// writes the two.
    pub fn new(opus: &'static [u8], json: &str) -> Self {
        let samples = recording::length(opus).expect("built-in recording");
        Self {
            opus,
            seconds: samples as f32 / recording::RATE as f32,
            caption: serde_json::from_str(json).expect("built-in caption"),
        }
    }

    pub fn duration(&self) -> f32 {
        self.seconds
    }

    /// Where the voice takes up again after a stop at `at`: half a word
    /// says nothing, so it says the one it was in from its start.
    fn resume(&self, at: f32) -> f32 {
        let said = |w: &&Word| w.s < at && at < w.e;
        self.caption.words.iter().find(said).map_or(at, |w| w.s)
    }
}

/// Plays what the feed gives and returns once that was heard.
type Speaker = dyn Fn(&mut Feed) -> Result<(), String> + Send + Sync;

#[derive(Default)]
pub(crate) struct Player {
    /// None where nobody hears it.
    speaker: Option<Arc<Speaker>>,
    worker: Option<mpsc::Sender<Job>>,
    current: Option<Arc<AtomicBool>>,
    /// The job a speaker holds up. Nothing else can play until it is over.
    stuck: Weak<AtomicBool>,
    ready: Option<mpsc::Receiver<Instant>>,
    waiting: f32,
    /// How long the voice takes to be back where it was stopped.
    again: f32,
    pub failed: bool,
}

struct Job {
    speaker: Arc<Speaker>,
    opus: &'static [u8],
    from: f32,
    speed: f32,
    stop: Arc<AtomicBool>,
    started: mpsc::Sender<Instant>,
}

impl Player {
    pub fn enable(&mut self) {
        self.speaker = Some(Arc::new(system));
    }

    pub fn stop(&mut self) {
        self.ready = None;
        if let Some(stop) = self.current.take() {
            stop.store(true, Ordering::Release);
        }
    }

    /// One worker even when moving quickly through a recording. Never wait
    /// for a sleeping device on the UI thread.
    pub fn play(&mut self, clip: &Clip, from: f32, speed: f32) {
        self.stop();
        let Some(speaker) = self.speaker.clone() else {
            return;
        };
        self.failed = self.stuck.strong_count() > 0;
        if self.failed {
            return;
        }
        let resume = clip.resume(from);
        let stop = Arc::new(AtomicBool::new(false));
        let (started, rx) = mpsc::channel();
        let job = Job {
            speaker,
            opus: clip.opus,
            from: resume,
            speed,
            stop: stop.clone(),
            started,
        };
        let _ = self.worker.get_or_insert_with(worker).send(job);
        self.current = Some(stop);
        self.ready = Some(rx);
        self.waiting = 0.;
        self.again = (from - resume) / speed;
    }

    /// How far the caption moves on in a frame of `frame` seconds. It holds
    /// until playback starts, and goes back to where the voice takes up
    /// again. No audio device still leaves a timed, silent reading.
    pub fn elapsed(&mut self, frame: f32) -> f32 {
        let Some(rx) = &self.ready else { return frame };
        self.waiting += frame;
        match rx.try_recv() {
            Ok(at) => {
                self.ready = None;
                at.elapsed().as_secs_f32() - self.again
            }
            Err(mpsc::TryRecvError::Empty) if self.waiting < 2. => 0.,
            Err(_) => {
                // A sleeping device mustn't hold the captions indefinitely
                // or start speaking when the tour has already moved on.
                if let Some(job) = &self.current {
                    self.stuck = Arc::downgrade(job);
                }
                self.stop();
                self.failed = true;
                frame
            }
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

fn worker() -> mpsc::Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    let thread = std::thread::Builder::new().name("narration".into());
    // Without a thread nobody takes the jobs, which reads as no speaker.
    let _ = thread.spawn(move || {
        for job in rx {
            // One that breaks down mustn't take the steps after it along.
            let run = catch_unwind(AssertUnwindSafe(|| job.run()));
            if let Err(reason) = run.unwrap_or_else(|_| Err("it broke down".into())) {
                tracing::warn!("Could not play narration: {reason}");
            }
        }
    });
    tx
}

impl Job {
    fn run(self) -> Result<(), String> {
        if self.stop.load(Ordering::Acquire) {
            return Ok(());
        }
        let mut pcm = recording::samples(self.opus).map_err(|e| e.to_string())?;
        let from = (self.from * recording::RATE as f32) as usize;
        pcm.drain(..from.min(pcm.len()));
        if pcm.is_empty() {
            // Asked for the very end. Nothing left to say is no failure.
            let _ = self.started.send(Instant::now());
            return Ok(());
        }
        let pcm = tempo::adjust(pcm, self.speed);
        (self.speaker)(&mut Feed::new(pcm, self.stop, self.started))
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn system(_: &mut Feed) -> Result<(), String> {
    Err("No speech output on this system".into())
}

#[cfg(test)]
mod tests;
