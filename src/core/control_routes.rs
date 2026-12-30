//! What the control API answers once a request is read: the help, a run
//! of what paired computers run for this one (their list is in
//! `control_list`), and the projects that can be pushed or pulled, a
//! transfer and a compare. Who is let in is `control::access`'s to say, and
//! the server is in `control.rs`.

use super::history_files::Files;
use super::history_tracking::Tracking;
use super::remote_offers::{Asking, Silent};
use super::run_clock::timed;
use super::state::ControlState;
use super::{Core, RemoteAsk, RunClock};
use crate::control;
use crate::control::access::Access;
use crate::control::commands::{Offered, Want, inputs_for, pick};
use crate::control::help::{Info, instructions};
use crate::control::http::{Reply, Request};
use crate::control::query::only;
use crate::control::run::{
    Collected, Ended, OUTPUT_ROOM, Reached, RunBody, never_started, result, seconds,
    unfound_in_time,
};
use crate::protocol::RunOf;
use serde_json::Value;
use std::time::Instant;

/// Where each note is, by its id.
const ONE_NOTE: &str = "/v1/scratchpad/";

impl Core {
    pub(super) async fn answer(&self, access: &Access, req: &Request) -> Reply {
        let help = matches!(req.path.as_str(), "/" | "/v1/help");
        if let Err(reply) = access.check(req, !help) {
            if reply.status == 401 && access.worth_telling(Instant::now()) {
                self.ui
                    .warn("Turned away a program that called the control API without its token.");
            }
            return reply;
        }
        // HEAD is GET, answered with the headers alone.
        let method = match req.method.as_str() {
            "HEAD" => "GET",
            other => other,
        };
        match (method, req.path.as_str()) {
            ("GET", "/" | "/v1/help") => self.help_reply(),
            (_, path) if super::control_proposals::routed(path) => {
                self.proposals_reply(method, req).await
            }
            ("POST", "/v1/notify") if req.header("content-length").is_none() => Reply::error(
                411,
                "Send the notification as JSON with a Content-Length header. See GET /v1/help.",
            ),
            ("POST", "/v1/notify") => self.notify_reply(&req.body).await,
            // Without one the body reads as empty, which no JSON is.
            ("POST", "/v1/events" | "/v1/groups" | "/v1/scratchpad")
                if req.header("content-length").is_none() =>
            {
                Reply::error(
                    411,
                    "Send the request as JSON in its body, with a Content-Length header. See \
                     GET /v1/help.",
                )
            }
            ("POST", "/v1/events") => self.events_reply(&req.body).await,
            (_, "/v1/events") => Reply::error(405, "Use POST for /v1/events."),
            ("GET", "/v1/scratchpad") => self.notes_reply(),
            ("POST", "/v1/scratchpad") => self.note_reply(&req.body).await,
            (_, "/v1/scratchpad") => Reply::error(405, "Use GET or POST for /v1/scratchpad."),
            (_, path) if path.starts_with(ONE_NOTE) => match method {
                "GET" => self.one_note_reply(&path[ONE_NOTE.len()..]),
                _ => Reply::error(
                    405,
                    "Use GET for one note, and POST /v1/scratchpad to change it.",
                ),
            },
            ("GET", "/v1/groups") => match only(&req.query, "computer") {
                Ok(None) => self.groups_reply(None).await,
                Ok(Some(computer)) => self.groups_there_reply(&computer).await,
                Err(reply) => reply,
            },
            ("POST", "/v1/groups") if !req.query.is_empty() => Reply::error(
                400,
                "POST /v1/groups edits this computer's own groups and reads nothing after a ?. \
                 Propose edits of another computer's groups with POST /v1/proposals.",
            ),
            ("POST", "/v1/groups") => self.groups_reply(Some(&req.body)).await,
            (_, "/v1/groups") => Reply::error(405, "Use GET or POST for /v1/groups."),
            ("GET", "/v1/ignores") => match only(&req.query, "computer") {
                Ok(computer) => self.ignores_there_reply(computer.as_deref()).await,
                Err(reply) => reply,
            },
            ("GET", "/v1/commands") => self.list_reply().await,
            // Without one the body is taken to be empty, and the program
            // told its run names no command.
            ("POST", "/v1/run") if req.header("content-length").is_none() => Reply::error(
                411,
                "Send the run as JSON in the request's body, with a Content-Length header. \
                 GET /v1/help shows a run.",
            ),
            ("POST", "/v1/run") => self.run_reply(&req.body).await,
            ("GET", "/v1/projects") => self.projects_reply().await,
            ("POST", "/v1/transfer") if req.header("content-length").is_none() => Reply::error(
                411,
                "Send the transfer as JSON in the request's body, with a Content-Length header. \
                 GET /v1/help shows a transfer.",
            ),
            ("POST", "/v1/transfer") => self.transfer_reply(&req.body).await,
            ("POST", "/v1/compare") if req.header("content-length").is_none() => Reply::error(
                411,
                "Send the compare as JSON in the request's body, with a Content-Length header. \
                 GET /v1/help shows a compare.",
            ),
            ("POST", "/v1/compare") => self.compare_reply(&req.body).await,
            (_, "/" | "/v1/help" | "/v1/commands" | "/v1/projects" | "/v1/ignores") => {
                Reply::error(405, format!("Use GET for {}.", req.path))
            }
            (_, "/v1/run" | "/v1/transfer" | "/v1/compare" | "/v1/notify") => {
                Reply::error(405, format!("Use POST for {}.", req.path))
            }
            _ => Reply::error(
                404,
                format!("There is no {}. GET /v1/help says what there is.", req.path),
            ),
        }
    }

    fn help_reply(&self) -> Reply {
        let s = self.ui.lock();
        match &s.control {
            ControlState::On { url, file } => Reply::text(
                "text/markdown; charset=utf-8",
                instructions(&Info {
                    url,
                    file,
                    computer: &s.me.name,
                }),
            ),
            _ => Reply::error(503, "The control API is being turned off."),
        }
    }

    async fn run_reply(&self, body: &[u8]) -> Reply {
        let timeout = self.shared.settings.read().await.remote_timeout;
        let ask = match RunBody::with_timeout(body, timeout) {
            Ok(ask) => ask,
            Err(reply) => return reply,
        };
        // The program's time is for all of it: it may give the call a
        // time of its own, only a little longer.
        let by = tokio::time::Instant::now() + ask.timeout;
        let mut cmd = match tokio::time::timeout_at(by, self.find(&ask.want)).await {
            Ok(Ok(cmd)) => cmd,
            Ok(Err(reply)) => return reply,
            Err(_) => {
                self.ui.warn(format!(
                    "A program on this computer asked for `{}`, and its {} ran out before \
                     the paired computers had all said what they run.",
                    ask.want.command.trim(),
                    seconds(ask.timeout)
                ));
                return unfound_in_time(&ask.want, ask.timeout);
            }
        };
        // One the app has built in runs no text there: it pulls files here.
        if cmd.command.builtin.is_some() {
            return self.builtin_reply(&ask, cmd, by).await;
        }
        let mut out = Collected::with_room(OUTPUT_ROOM);
        let clock = RunClock::default();
        let mut record = None;
        let run = self.run_found(&ask, &mut cmd, &mut out, (&clock, &mut record));
        // Leaving the call hangs up, which stops the command there.
        let ran = tokio::time::timeout_at(by, run).await;
        let (label, name) = (&cmd.command.label, &cmd.computer_name);
        let ended = match ran {
            Ok(Ok(ended)) => ended,
            Ok(Err(reply)) => return reply,
            Err(_) if out.reached != Reached::Started => {
                self.ui.warn(format!(
                    "A program on this computer asked {name} for `{label}`, which hadn't \
                     started when the program's {} ran out.",
                    seconds(ask.timeout)
                ));
                return never_started(&cmd, out.reached, ask.timeout);
            }
            Err(_) => Ended::TimedOut,
        };
        let took = clock.end(None);
        let [within, after] = timed(took);
        if let Some(record) = record {
            if let Ended::Lost(why) = &ended {
                record.print(true, why.as_str());
            }
            record.finish(match &ended {
                Ended::Exited(Some(code)) => super::Outcome::Exited(*code),
                Ended::Exited(None) => super::Outcome::Stopped,
                Ended::TimedOut => super::Outcome::TimedOut,
                Ended::Lost(_) => super::Outcome::Failed,
            });
        }
        let ran = format!("A program on this computer ran `{label}` on {name}");
        let ui = &self.ui;
        match &ended {
            Ended::Exited(Some(code)) => ui.info(format!("{ran}: exit code {code}{within}.")),
            Ended::Exited(None) => ui.info(format!("{ran}: it was stopped there{after}.")),
            Ended::TimedOut => ui.info(format!(
                "{ran}: stopped after its {} ran out.",
                seconds(ask.timeout)
            )),
            Ended::Lost(why) => ui.warn(format!("{ran}, and lost the run{after}: {why}")),
        }
        Reply::json(200, &result(&cmd, &out, &ended, took.unwrap_or_default()))
    }

    /// The command a program means, among what paired computers say they
    /// run for this one.
    async fn find(&self, want: &Want) -> Result<Offered, Reply> {
        // One computer answers for an id, or for a name on a computer the
        // program names, and `run_found` asks it. Asking them all would
        // make each such run wait for a computer that is switched off.
        if want.of_one_computer() {
            match pick(&self.known_offers(), want) {
                Ok(cmd) => return Ok(cmd.clone()),
                // Asking again can't say which of several the program means.
                Err(reply) if reply.status != 404 => return Err(reply),
                Err(_) => {}
            }
        }
        // A bare name is every computer's to answer for: another may use
        // it too, and choosing between them is not this computer's to do.
        let silent = self.ask_around(Asking::Run).await.silent;
        // Among all that is known, a silent computer's commands included:
        // its run must not go to another computer that keeps a command of
        // the same name.
        match pick(&self.known_offers(), want) {
            Ok(cmd) => Ok(cmd.clone()),
            Err(reply) => Err(not_found(reply, &silent)),
        }
    }

    /// Runs `cmd` on its computer for a program. That computer says what
    /// it runs once more first, a moment before the command starts, and
    /// `cmd` becomes the command as it is then: one renamed since the
    /// program read the list is no longer the one it named. The run is
    /// timed, and has its place in the history, once it starts.
    async fn run_found(
        &self,
        ask: &RunBody,
        cmd: &mut Offered,
        out: &mut Collected,
        (clock, record): (&RunClock, &mut Option<Tracking>),
    ) -> Result<Ended, Reply> {
        let failed = |cmd: &Offered, e: anyhow::Error| {
            let (label, name) = (&cmd.command.label, &cmd.computer_name);
            let reply = crate::control::run::not_run(&e, name);
            let why = reply.why();
            self.ui.warn(format!(
                "A program on this computer asked {name} for `{label}`: {why}"
            ));
            reply
        };
        let reached = self.reach_for_run(cmd.computer).await;
        let conn = reached.map_err(|e| failed(cmd, e))?;
        let now = pick(&self.known_offers(), &ask.want)?.clone();
        if now.computer != cmd.computer {
            // Only when commands change between two looks at them.
            return Err(Reply::error(
                503,
                format!(
                    "What `{}` names changed as it was about to run. Ask again.",
                    ask.want.command.trim()
                ),
            ));
        }
        *cmd = now;
        let given = inputs_for(&cmd.command, &ask.inputs)?;
        if !cmd.command.file_inputs().is_empty() {
            out.sent = Some(control::run_files::sent(&given.files));
        }
        let call = RemoteAsk {
            peer: cmd.computer,
            run: RunOf {
                project: cmd.command.project,
                command: cmd.command.id,
                chain: cmd.command.chain.as_ref().map(|c| c.stamp.clone()),
                inputs: given.values,
            },
            files: given.files,
        };
        // Its program may remove them as soon as it has its answer.
        let mut files = Files::asked(&call);
        files.keep(&self.ui).await;
        let ran = self.follow_program(conn, &call, clock, |event| {
            if event == crate::net::RunEvent::Started && record.is_none() {
                let source = format!("Control API · On {}", cmd.computer_name);
                let run = super::PastRun::remote(&call, source);
                let run = run.with_files(files.listed.clone());
                *record = Some(run.track(&self.ui, clock));
            }
            if let Some(record) = record {
                record.told(&event);
            }
            out.told(event);
        });
        match ran.await {
            Ok(code) => Ok(Ended::Exited(code)),
            // It may have done part of its work. Its program gets what it
            // printed, not word that its computer couldn't be reached,
            // which reads as nothing having run.
            Err(e) if out.reached == Reached::Started => Ok(Ended::Lost(format!("{e:#}"))),
            Err(e) => Err(failed(cmd, e)),
        }
    }
}

/// A command that isn't found may be on a computer that didn't answer.
fn not_found(reply: Reply, silent: &[Silent]) -> Reply {
    if reply.status != 404 || silent.is_empty() {
        return reply;
    }
    let names: Vec<&str> = silent.iter().map(|s| s.name.as_str()).collect();
    let said: Value = serde_json::from_slice(&reply.body).unwrap_or_default();
    Reply::error(
        502,
        format!(
            "{} These paired computers didn't answer, and may run it: {}.",
            said["error"].as_str().unwrap_or_default(),
            names.join(", ")
        ),
    )
}
