//! Just enough HTTP/1.1 for the control API: one request per connection,
//! read whole, and one answer. Hand-rolled so that the app takes on no web
//! server for three routes on the loopback address.

use serde_json::json;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// The request line and headers together.
const MAX_HEAD: usize = 16 * 1024;
/// A run's values for its inputs fit many times over.
const MAX_BODY: usize = 1024 * 1024;
/// A client that says nothing more doesn't keep its connection for ever.
const READ_WAIT: Duration = Duration::from_secs(15);

#[derive(Debug, PartialEq)]
pub struct Request {
    pub method: String,
    /// Without what follows a `?`.
    pub path: String,
    /// What follows it, as it was sent (`query`).
    pub query: String,
    /// Names in lower case.
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        let found = self.headers.iter().find(|(n, _)| *n == name);
        found.map(|(_, value)| value.as_str())
    }
}

#[derive(Debug, PartialEq)]
pub struct Reply {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
    /// For a 429: how many seconds until a client may try again, which
    /// the `Retry-After` header says.
    pub retry_after: Option<u64>,
}

impl Reply {
    pub fn json(status: u16, value: &serde_json::Value) -> Reply {
        let mut body = serde_json::to_vec(value).unwrap_or_default();
        body.push(b'\n');
        Reply {
            status,
            content_type: "application/json",
            body,
            retry_after: None,
        }
    }

    /// The same reply, saying a client may try again in `seconds`.
    pub fn after(self, seconds: u64) -> Reply {
        Reply {
            retry_after: Some(seconds),
            ..self
        }
    }

    /// What went wrong and what to do, as every error here is answered.
    pub fn error(status: u16, message: impl Into<String>) -> Reply {
        Reply::json(status, &json!({ "error": message.into() }))
    }

    /// What an error says went wrong.
    pub fn why(&self) -> String {
        let body: serde_json::Value = serde_json::from_slice(&self.body).unwrap_or_default();
        body["error"].as_str().unwrap_or_default().into()
    }

    pub fn text(content_type: &'static str, body: String) -> Reply {
        Reply {
            status: 200,
            content_type,
            body: body.into_bytes(),
            retry_after: None,
        }
    }
}

/// Reads one request, or says why there is none to answer.
pub async fn read<S: AsyncRead + AsyncWrite + Unpin>(stream: &mut S) -> Result<Request, Reply> {
    match tokio::time::timeout(READ_WAIT, read_whole(stream)).await {
        Ok(r) => r,
        Err(_) => Err(Reply::error(408, "The request took too long to arrive.")),
    }
}

async fn read_whole<S: AsyncRead + AsyncWrite + Unpin>(stream: &mut S) -> Result<Request, Reply> {
    let cut_short = || Reply::error(400, "The connection ended before the request did.");
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let (head_end, body_at) = loop {
        if let Some(found) = head_end(&buf) {
            break found;
        }
        if buf.len() > MAX_HEAD {
            return Err(Reply::error(
                431,
                "The request's headers are over 16 KiB. Send fewer.",
            ));
        }
        match stream.read(&mut chunk).await {
            Ok(n) if n > 0 => buf.extend_from_slice(&chunk[..n]),
            _ => return Err(cut_short()),
        }
    };
    let mut body = buf.split_off(body_at);
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut req = Request::parse(&head)?;
    if req.header("transfer-encoding").is_some() {
        return Err(Reply::error(
            411,
            "Send the body whole, with a Content-Length header.",
        ));
    }
    let length = match req.header("content-length") {
        None => 0,
        Some(n) => n
            .trim()
            .parse::<usize>()
            .map_err(|_| Reply::error(400, "The Content-Length header isn't a number of bytes."))?,
    };
    if length > MAX_BODY {
        return Err(Reply::error(413, "The request's body is over 1 MiB."));
    }
    let waits = req.header("expect");
    if waits.is_some_and(|e| e.eq_ignore_ascii_case("100-continue")) && body.len() < length {
        let go = stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").await;
        go.map_err(|_| cut_short())?;
        stream.flush().await.map_err(|_| cut_short())?;
    }
    while body.len() < length {
        match stream.read(&mut chunk).await {
            Ok(n) if n > 0 => body.extend_from_slice(&chunk[..n]),
            _ => return Err(cut_short()),
        }
    }
    body.truncate(length);
    req.body = body;
    Ok(req)
}

impl Request {
    /// The request line and headers alone, without the blank line after.
    pub fn parse(head: &str) -> Result<Request, Reply> {
        let (method, target, headers) = parse_head(head.trim_end_matches(['\r', '\n']))?;
        let (path, query) = target.split_once('?').unwrap_or((&target, ""));
        Ok(Request {
            method,
            path: path.to_string(),
            query: query.to_string(),
            headers,
            body: Vec::new(),
        })
    }
}

type Head = (String, String, Vec<(String, String)>);

fn parse_head(head: &str) -> Result<Head, Reply> {
    let not_http = || Reply::error(400, "That isn't an HTTP request.");
    let mut lines = head.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l));
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (first.next(), first.next(), first.next(), first.next())
    else {
        return Err(not_http());
    };
    if !version.starts_with("HTTP/1.") || !target.starts_with('/') {
        return Err(not_http());
    }
    let mut headers = Vec::new();
    for line in lines {
        let (name, value) = line.split_once(':').ok_or_else(not_http)?;
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
    }
    Ok((method.to_string(), target.to_string(), headers))
}

/// Where the head ends and the body starts: at the first empty line.
/// Lines end in `\r\n`, or in a line feed alone as a request typed by hand
/// has them.
fn head_end(buf: &[u8]) -> Option<(usize, usize)> {
    let ends = buf.iter().enumerate().filter(|(_, b)| **b == b'\n');
    ends.map(|(at, _)| at).find_map(|at| {
        let after = match buf.get(at + 1..)? {
            [b'\n', ..] => 2,
            [b'\r', b'\n', ..] => 3,
            _ => return None,
        };
        Some((at, at + after))
    })
}

/// Sends the answer, the only one on its connection: its headers alone
/// to a HEAD request, which says the length a GET would get. No header lets
/// a web page read it: the API is for programs on this computer, not
/// browsers.
pub async fn write<S: AsyncWrite + Unpin>(
    stream: &mut S,
    reply: &Reply,
    head_only: bool,
) -> std::io::Result<()> {
    let retry = match reply.retry_after {
        Some(s) => format!("Retry-After: {s}\r\n"),
        None => String::new(),
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\n{retry}Connection: close\r\n\r\n",
        reply.status,
        reason(reply.status),
        reply.content_type,
        reply.body.len()
    );
    let mut out = head.into_bytes();
    if !head_only {
        out.extend_from_slice(&reply.body);
    }
    stream.write_all(&out).await?;
    stream.flush().await
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Content Too Large",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Error",
    }
}

#[cfg(test)]
#[path = "http_tests.rs"]
mod tests;
