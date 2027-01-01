//! What the control API answers once a request is read: the help, and which
//! part of the core answers each other path. Who is let in is
//! `control::access`'s to say, and the server is in `control.rs`.

use super::Core;
use super::control_list::takes;
use super::state::ControlState;
use crate::control::access::Access;
use crate::control::help::{Info, Part, part_of};
use crate::control::http::{Reply, Request};
use std::time::Instant;

/// Where each note is, by its id.
const ONE_NOTE: &str = "/v1/scratchpad/";

/// The paths that take a request in its body, what that is, and the topic
/// of the help that shows one.
const TAKE_A_BODY: [(&str, &str, &str); 9] = [
    ("/v1/run", "run", "run"),
    ("/v1/transfer", "transfer", "transfer"),
    ("/v1/compare", "compare", "transfer"),
    ("/v1/notify", "notification", "notify"),
    ("/v1/events", "request", "events"),
    ("/v1/transfer-events", "request", "events"),
    ("/v1/groups", "edit", "groups"),
    ("/v1/scratchpad", "request", "scratchpad"),
    ("/v1/proposals", "proposal", "propose"),
];

impl Core {
    pub(super) async fn answer(&self, access: &Access, req: &Request) -> Reply {
        let path = req.path.as_str();
        let help = matches!(path, "/" | "/v1/help");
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
        let body = TAKE_A_BODY.iter().find(|(p, ..)| *p == path);
        if let ("POST", Some((_, what, topic))) = (method, body)
            && let Some((status, why)) = unreadable(req)
        {
            let why = why.replace("{what}", what);
            let why = format!("{why} GET /v1/help?topic={topic} shows one.");
            return Reply::error(status, why);
        }
        let proposals = super::control_proposals::routed(path);
        // Answered as if it weren't there, `?brief` would get the program all
        // that it asked not to read.
        let reads = body.is_some() || proposals;
        if method != "GET" && reads && !req.query.is_empty() {
            return Reply::error(400, no_query(path));
        }
        match (method, path) {
            _ if proposals => self.proposals_reply(method, req).await,
            ("GET", "/" | "/v1/help") => self.help_reply(&req.query),
            ("GET", _) if takes(path).is_some() => self.a_list(path, &req.query).await,
            ("GET", _) if path.starts_with(ONE_NOTE) => {
                self.one_note_reply(&path[ONE_NOTE.len()..], &req.query)
            }
            ("POST", "/v1/run") => self.run_reply(&req.body).await,
            ("POST", "/v1/transfer") => self.transfer_reply(&req.body).await,
            ("POST", "/v1/compare") => self.compare_reply(&req.body).await,
            ("POST", "/v1/notify") => self.notify_reply(&req.body).await,
            ("POST", "/v1/events") => self.events_reply(&req.body).await,
            ("POST", "/v1/transfer-events") => self.transfer_events_reply(&req.body).await,
            ("POST", "/v1/scratchpad") => self.note_reply(&req.body).await,
            ("POST", "/v1/groups") => self.group_edit_reply(&req.body).await,
            _ => refused(path, body.is_some()),
        }
    }

    /// The whole help, its short version or some parts of it.
    fn help_reply(&self, query: &str) -> Reply {
        let part = match Part::read(query) {
            Ok(part) => part,
            Err(reply) => return reply,
        };
        let s = self.ui.lock();
        match &s.control {
            ControlState::On { url, file } => {
                let info = Info {
                    url,
                    file,
                    computer: &s.me.name,
                };
                Reply::text("text/markdown; charset=utf-8", part_of(&part, &info))
            }
            _ => Reply::error(503, "The control API is being turned off."),
        }
    }
}

/// Why no JSON can be read from the body of `req`, with the status for it.
fn unreadable(req: &Request) -> Option<(u16, &'static str)> {
    if req.header("content-length").is_none() {
        let why = "Send the {what} as JSON in the request's body, with a Content-Length header.";
        return Some((411, why));
    }
    if req.body.is_empty() {
        let why = "The body is empty. Give the {what} as JSON after `-d`, or the file it is in \
                   with `-d @<path>`. `-d @-` sends nothing where the token goes that way.";
        return Some((400, why));
    }
    if std::str::from_utf8(&req.body).is_err() {
        // What curl gets there comes in the code page of the system.
        let why = "The body isn't UTF-8, as Git Bash on Windows changes letters such as ö on a \
                   command line. Write the {what} to a file and send it with `-d @<path>`.";
        return Some((400, why));
    }
    None
}

/// What `path` says to a request that asks something after a `?`, where
/// only its body is read.
fn no_query(path: &str) -> String {
    let instead = match path {
        "/v1/run" | "/v1/transfer" | "/v1/compare" => {
            " For a short answer, give \"brief\": true in the body."
        }
        "/v1/groups" => {
            " It edits this computer's own groups. Propose edits of another computer's groups \
             with POST /v1/proposals."
        }
        _ => "",
    };
    format!("This request to {path} reads nothing after a ?.{instead}")
}

/// What a path says to a method it has no use for, or one that isn't there.
fn refused(path: &str, takes_a_body: bool) -> Reply {
    if path.starts_with(ONE_NOTE) {
        return Reply::error(
            405,
            "Use GET for one note, and POST /v1/scratchpad to change it.",
        );
    }
    let read = matches!(path, "/" | "/v1/help") || takes(path).is_some();
    let ways = match (read, takes_a_body) {
        (true, true) => "GET or POST",
        (true, false) => "GET",
        (false, true) => "POST",
        (false, false) => {
            let why = format!("There is no {path}. GET /v1/help?brief says what there is.");
            return Reply::error(404, why);
        }
    };
    Reply::error(405, format!("Use {ways} for {path}."))
}
