//! A pass waits for its turn among all that writes files here, while its
//! session goes on listening.

use super::files::files_changed;
use super::{Session, heard};
use crate::core::Core;
use crate::core::aside::{Behind, Turn};
use crate::core::continuous::hold::Heard;
use crate::core::continuous::state::OnNow;
use crate::core::continuous::words::End;
use crate::file_watch::State;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use tokio::time::{sleep, sleep_until};
use tokio_util::sync::CancellationToken;

/// How long it waits for another one before it says so: most of them are
/// through in a moment.
const QUIETLY: Duration = Duration::from_secs(2);

/// What came first.
enum Came<'a> {
    Turn(Turn<'a>),
    Stop,
    Files(State),
    Heard(Heard),
    /// Something else that it goes by changed, or it is time to look.
    News,
}

impl Session {
    /// Whatever comes before its turn is taken in, and then it asks for its
    /// turn again.
    pub(super) async fn turn<'a>(
        &mut self,
        core: &'a Core,
        gives_way: &CancellationToken,
        stop: &CancellationToken,
        news: &mut watch::Receiver<u64>,
    ) -> Result<Turn<'a>, Option<End>> {
        // Since it asked first.
        let since = *self.queues.get_or_insert_with(Instant::now);
        let speaks = since + QUIETLY;
        let report = &self.report;
        let queues = AtomicBool::new(false);
        let waits = |behind| {
            queues.store(behind == Behind::Aside, Relaxed);
            match behind {
                Behind::Window => report.stands(OnNow::GivesWay),
                Behind::Aside if Instant::now() >= speaks => report.stands(OnNow::Queues),
                Behind::Aside => {}
            }
        };
        let came = {
            let turn = core.turn_aside(gives_way.clone(), waits);
            let time = sleep(super::TICK);
            tokio::pin!(turn, time);
            let mut silent = Instant::now() < speaks;
            loop {
                tokio::select! {
                    turn = &mut turn => break Came::Turn(turn),
                    () = stop.cancelled() => break Came::Stop,
                    _ = news.changed() => break Came::News,
                    state = files_changed(&mut self.files) => break Came::Files(state),
                    heard = heard(&mut self.hold) => break Came::Heard(heard),
                    () = &mut time => break Came::News,
                    () = sleep_until(speaks.into()), if silent => {
                        silent = false;
                        if queues.load(Relaxed) {
                            report.stands(OnNow::Queues);
                        }
                    }
                }
            }
        };
        match came {
            Came::Turn(turn) => {
                self.queues = None;
                return Ok(turn);
            }
            Came::Stop => return Err(Some(End::Stopped)),
            Came::Files(state) => self.noticed(state),
            Came::Heard(heard) => return Err(self.hear(heard)),
            Came::News => {}
        }
        Err(None)
    }
}
