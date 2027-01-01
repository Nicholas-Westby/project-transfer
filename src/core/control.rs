//! The control API's server: listens on the loopback address and lets in
//! the programs `control::access` allows. What they are answered is in
//! `control_routes.rs`.

use super::Core;
use super::state::ControlState;
use crate::control::access::{self, Access};
use crate::control::http;
use crate::model::ControlApi;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info};

/// Programs answered at once; more wait their turn. A run holds its place
/// until it ends, and nothing reaches the token check without one, so
/// this is what a flood of connections can cost the app.
const AT_ONCE: usize = 64;

/// Whether this copy answers other programs, and on which port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlPort {
    /// Never, whatever the settings say: for tests that don't use it.
    Never,
    /// Tried first; another free port when it is taken. 0 is any port.
    At(u16),
}

/// The server while it listens.
pub(super) struct Serving {
    accepting: JoinHandle<()>,
    /// Ends the requests being answered.
    stop: CancellationToken,
}

impl Serving {
    /// Stops listening and hangs up on every program still waiting, which
    /// stops the commands they started.
    async fn end(self) {
        self.stop.cancel();
        self.accepting.abort();
        // Until the listener is gone, so the port is free to bind again.
        let _ = self.accepting.await;
    }
}

impl Core {
    /// Starts or stops the server so that it matches the settings.
    pub(super) async fn apply_control(&self) {
        let ControlPort::At(preferred) = self.control_port else {
            return;
        };
        // One at a time: starting up and a change of the setting can meet.
        let mut serving = self.control.lock().await;
        let on = self.shared.settings.read().await.control_api == ControlApi::On;
        if !on {
            if let Some(was) = serving.take() {
                was.end().await;
                info!("the control API is off");
            }
            // Also one a copy that didn't get to tidy up left behind.
            access::forget(self.shared.store.root());
            self.ui.update(|s| s.control = ControlState::Off);
            return;
        }
        if serving.is_some() {
            return;
        }
        let state = match self.listen_for_programs(preferred).await {
            Ok((now, state)) => {
                *serving = Some(now);
                state
            }
            Err(e) => {
                let why = format!(
                    "The control API could not start: {e:#}. Turn it off and on again in \
                     Settings to try once more."
                );
                self.ui
                    .error(format!("{why} Until then other programs can't use it."));
                ControlState::Failed(why)
            }
        };
        self.ui.update(|s| s.control = state);
    }

    async fn listen_for_programs(&self, preferred: u16) -> anyhow::Result<(Serving, ControlState)> {
        let on = |port| SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let listener = match TcpListener::bind(on(preferred)).await {
            Ok(l) => l,
            Err(_) if preferred != 0 => TcpListener::bind(on(0)).await?,
            Err(e) => return Err(e.into()),
        };
        let port = listener.local_addr()?.port();
        let home = self.shared.store.root();
        let access = Arc::new(Access::at(home, port)?);
        let (url, file) = (access::url(port), home.join(access::FILE));
        if preferred != 0 && port != preferred {
            self.ui.warn(format!(
                "Port {preferred} was in use, so the control API answers at {url}. Programs \
                 find that in {}.",
                file.display()
            ));
        }
        info!("the control API answers at {url}");
        let stop = CancellationToken::new();
        let accepting = tokio::spawn(self.clone().accept_programs(listener, access, stop.clone()));
        Ok((Serving { accepting, stop }, ControlState::On { url, file }))
    }

    async fn accept_programs(
        self,
        listener: TcpListener,
        access: Arc<Access>,
        stop: CancellationToken,
    ) {
        let places = Arc::new(Semaphore::new(AT_ONCE));
        loop {
            let Ok(place) = places.clone().acquire_owned().await else {
                return;
            };
            let stream = match listener.accept().await {
                Ok((stream, _)) => stream,
                Err(e) => {
                    // Usually out of file descriptors; back off.
                    debug!("could not accept a control API connection: {e}");
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                }
            };
            let (core, access, stop) = (self.clone(), access.clone(), stop.clone());
            tokio::spawn(async move {
                let _place = place;
                tokio::select! {
                    _ = core.serve_program(stream, &access) => {}
                    _ = stop.cancelled() => debug!("hung up on a program: the control API is off"),
                }
            });
        }
    }

    async fn serve_program(&self, mut stream: TcpStream, access: &Access) {
        let started = Instant::now();
        let mut head_only = false;
        let reply = match http::read(&mut stream).await {
            Ok(req) => {
                head_only = req.method == "HEAD";
                let reply = match req.path.as_str() {
                    // A program that leaves stops waiting, which hangs up
                    // on its run and so stops the command, and gives its
                    // place here back. Not for the others: a client may
                    // close its side once it has asked.
                    "/v1/run" | "/v1/events" | "/v1/transfer-events" => tokio::select! {
                        biased;
                        r = self.answer(access, &req) => r,
                        _ = gone(&mut stream) => {
                            info!("control API: a program left {} before its answer", req.path);
                            return;
                        }
                    },
                    _ => self.answer(access, &req).await,
                };
                // Never the body or a header: they hold values and the token.
                let said = format!(
                    "control API: {} {} answered {} after {} ms",
                    req.method,
                    req.path,
                    reply.status,
                    started.elapsed().as_millis()
                );
                match reply.status {
                    // Anything on this computer can ask without the token,
                    // a web page included, and as often as it likes: not
                    // worth a line each in a log that is kept for days.
                    401 | 403 => debug!("{said}"),
                    _ => info!("{said}"),
                }
                reply
            }
            Err(reply) => {
                debug!("control API: answered {} to a bad request", reply.status);
                reply
            }
        };
        if http::write(&mut stream, &reply, head_only).await.is_ok() {
            let _ = stream.shutdown().await;
        }
    }
}

/// Ends when the program on the other end of `stream` has hung up.
async fn gone(stream: &mut TcpStream) {
    let mut rest = [0u8; 512];
    while matches!(stream.read(&mut rest).await, Ok(n) if n > 0) {}
}
