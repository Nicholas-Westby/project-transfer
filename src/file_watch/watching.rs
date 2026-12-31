//! Goes by what the system says and by a look every so often, and starts
//! anew where the system tells of a folder no more.

use super::look::{Found, look};
use super::next::Next;
use super::root::{Root, Since, roots, since};
use super::system::{Nudge, System, tells};
use super::{Asks, Debounce, Place, Slow, State, Timing};
use crate::manifest::Reads;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::{JoinHandle, spawn_blocking};
use tokio::time::{Instant, sleep_until};

/// So many times in a row the system may give up soon after it was asked.
const GIVES_UP: u32 = 5;

/// Why one watch is over and the next has to start.
enum Anew {
    /// Another folder is in one of the places, or the one that was away.
    Folder,
    /// The system tells no more of one that is there.
    GaveUp,
}

pub(super) async fn watching(
    places: Vec<Place>,
    timing: Timing,
    mut asks: Asks,
    tell: watch::Sender<State>,
) {
    let mut gave_up = 0;
    loop {
        let began = Instant::now();
        gave_up = match watching_these(&places, timing, asks, &tell).await {
            None => return,
            Some(Anew::GaveUp) if began.elapsed() < timing.look => gave_up + 1,
            Some(_) => 0,
        };
        if gave_up == GIVES_UP {
            asks = Asks::Nothing;
        }
    }
}

/// None if it can't go on at all.
async fn watching_these(
    places: &[Place],
    timing: Timing,
    asks: Asks,
    tell: &watch::Sender<State>,
) -> Option<Anew> {
    let nudge = Arc::new(Nudge::default());
    let (hears, all) = (nudge.clone(), places.to_vec());
    let started = spawn_blocking(move || {
        let these = roots(&all);
        // What the rules mean goes by what is in the folders (`Conditional`).
        let first = look(all, Reads::Files);
        let system = match asks != Asks::Nothing && tells(&first.places) {
            true => System::start(&first.places, &first.folders, asks, hears),
            false => Err(Slow::Untold),
        };
        (these, first, system)
    });
    let (mut these, mut found, system) = started.await.ok()?;
    let (system, slow) = match system {
        Ok(s) => (Some(Arc::new(s)), None),
        Err(why) => (None, Some(why)),
    };
    if let Some(why) = slow {
        tracing::info!("looking for changes every few seconds: {why:?}");
    }
    tell.send_modify(|s| {
        s.changes += 1;
        (s.slow, s.took) = (slow, Some(found.took));
    });
    // To start anew all of it is read once more, so not too often.
    let often = |took: Duration| timing.often.max(took * 20);
    // At most about a hundredth of the time, or a twentieth.
    let pause = |took: Duration| match tell.borrow().slow {
        None => timing.look.max(took * 100),
        Some(_) => often(took),
    };
    let soon = |took: Duration| timing.most.max(took * 20);
    let mut debounce = Debounce::new(timing.quiet, timing.most);
    let mut next = Next::after(pause(found.took));
    let mut closely = Instant::now() + timing.closely(found.took);
    let mut behind = false;
    // The one that goes on, and whether it is for what the system lost:
    // folders may be new then that it isn't to watch.
    let mut looking: Option<(JoinHandle<Found>, bool)> = None;
    let mut there = Instant::now() + often(found.took);
    let mut gave_up = false;
    let changed = |debounce: &mut Debounce| {
        let now = std::time::Instant::now();
        let begins = debounce.due().is_none();
        tell.send_if_modified(|s| {
            s.stirs += u64::from(begins);
            s.latest = Some(now);
            begins
        });
        debounce.noted(now);
    };
    loop {
        let due = debounce.due().map(Instant::from_std);
        tokio::select! {
            () = nudge.told() => {
                let said = nudge.take();
                if let (Some(s), false) = (&system, said.folders.is_empty()) {
                    let s = s.clone();
                    let added = spawn_blocking(move || s.add(said.folders));
                    if let Ok(Err(why)) = added.await {
                        tell.send_modify(|s| s.slow = Some(why));
                        next.done(pause(found.took), soon(found.took));
                    }
                }
                if said.changed {
                    changed(&mut debounce);
                }
                if said.gone {
                    // A disk can give the next one the number of this one.
                    these.fill(Root::Nothing);
                }
                gave_up |= said.gave_up;
                if said.unsure {
                    next.lost(soon(found.took));
                }
            }
            () = sleep_until(there) => {
                let all = places.to_vec();
                if let Ok(now) = spawn_blocking(move || roots(&all)).await {
                    match since(&mut these, &now) {
                        Since::Another => return Some(Anew::Folder),
                        // No system tells of a drive that was unplugged.
                        Since::Gone => changed(&mut debounce),
                        Since::AsBefore => {}
                    }
                    if gave_up && now.iter().any(|r| *r != Root::Nothing) {
                        return Some(Anew::GaveUp);
                    }
                }
                there = Instant::now() + often(found.took);
            }
            () = sleep_until(due.unwrap_or(next.at)), if due.is_some() => {
                debounce.clear();
                let behind = std::mem::take(&mut behind);
                tell.send_modify(|s| {
                    s.changes += 1;
                    s.behind += u64::from(behind);
                });
            }
            () = sleep_until(next.at), if looking.is_none() => {
                // By the rules as they were given: what the last look found
                // beside a folder can be gone by this one.
                let all = places.to_vec();
                let reads = match closely <= Instant::now() {
                    true => Reads::Files,
                    false => Reads::Lists,
                };
                let lost = next.begins();
                looking = Some((spawn_blocking(move || look(all, reads)), lost));
            }
            Some((now, lost)) = async {
                match looking.as_mut() {
                    Some((l, lost)) => Some((l.await, *lost)),
                    None => None,
                }
            }, if looking.is_some() => {
                looking = None;
                if let Ok(now) = now {
                    let differs = now.digest != found.digest;
                    if differs {
                        changed(&mut debounce);
                        behind |= now.behind;
                    }
                    if let Some(s) = &system {
                        s.goes_by(&now.places);
                    }
                    if let (Some(s), true) = (&system, asks == Asks::Each && (differs || lost)) {
                        let (s, folders) = (s.clone(), now.folders.clone());
                        let all = move || s.watch_all(&folders);
                        if let Ok(Err(why)) = spawn_blocking(all).await {
                            tell.send_modify(|s| s.slow = Some(why));
                        }
                    }
                    if now.reads == Reads::Files {
                        closely = Instant::now() + timing.closely(now.took);
                    }
                    found = now;
                }
                next.done(pause(found.took), soon(found.took));
            }
        }
    }
}
