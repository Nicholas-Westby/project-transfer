//! Where an error happened: on this computer, on the other one, or in the
//! connection between them. Errors say so by their type, as their words
//! often can't: a folder kept at the same path on both computers fails to
//! read with the same words on either.

use super::client::NotThePairedComputer;
use super::older::OlderVersion;
use crate::model::Direction;
use std::fmt;

/// Where an error happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Here,
    /// On the other computer: what it reported, or how it is set up.
    Peer,
    /// In the connection: it could not be made, broke, or carried
    /// something unreadable.
    Connection,
}

impl Place {
    /// Where `e` happened. An error marked neither on the other computer
    /// nor in the connection happened here.
    pub fn of(e: &anyhow::Error) -> Place {
        let there = e.downcast_ref::<OnPeer>().is_some()
            || e.downcast_ref::<OlderVersion>().is_some()
            || e.downcast_ref::<NotAllowed>().is_some()
            // A refusal of the other computer's, as any other it sends.
            || e.downcast_ref::<super::TooSoon>().is_some();
        if there {
            Place::Peer
        } else if e.downcast_ref::<Disconnected>().is_some()
            || e.downcast_ref::<NotThePairedComputer>().is_some()
        {
            Place::Connection
        } else {
            Place::Here
        }
    }
}

/// What the other computer reported, word for word, or a sentence about
/// how it is set up.
#[derive(Debug)]
pub struct OnPeer(pub String);

impl fmt::Display for OnPeer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for OnPeer {}

/// `text` as an error on the other computer.
pub fn on_peer(text: impl Into<String>) -> anyhow::Error {
    anyhow::Error::new(OnPeer(text.into()))
}

/// The computer called `by` lets this one push or pull nothing.
#[derive(Debug)]
pub struct NotAllowed {
    pub by: String,
    pub direction: Direction,
}

impl NotAllowed {
    /// `me` is what this computer is called where that is read.
    pub fn said(&self, me: &str) -> String {
        let NotAllowed { by, direction } = self;
        let (go, going) = match direction {
            Direction::Push => ("push to", "pushing"),
            Direction::Pull => ("pull from", "pulling"),
        };
        format!("{by} doesn't let {me} {go} it. Allow {going} for it on {by}, then try again.")
    }
}

impl fmt::Display for NotAllowed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.said("this computer"))
    }
}

impl std::error::Error for NotAllowed {}

/// A connection that failed, in the words of its error.
#[derive(Debug)]
pub struct Disconnected(anyhow::Error);

impl fmt::Display for Disconnected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Always the whole chain: an error shown with `{:#}` shows each
        // cause plainly, and this one keeps its causes inside.
        for (i, cause) in self.0.chain().enumerate() {
            if i > 0 {
                f.write_str(": ")?;
            }
            match closed(cause) {
                true => f.write_str("The other computer closed the connection")?,
                false => write!(f, "{cause}")?,
            }
        }
        Ok(())
    }
}

impl std::error::Error for Disconnected {}

/// Whether `cause` is that the other computer closed the connection, as
/// it does when the app quits there. The words for it are the system's or
/// those of the TLS library, which link to its manual.
fn closed(cause: &(dyn std::error::Error + 'static)) -> bool {
    use std::io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof};
    let ends = [
        UnexpectedEof,
        ConnectionReset,
        ConnectionAborted,
        BrokenPipe,
    ];
    let io = cause.downcast_ref::<std::io::Error>();
    io.is_some_and(|io| ends.contains(&io.kind()))
}

/// Whether the other computer closed the connection, which `e` came of.
pub fn hung_up(e: &anyhow::Error) -> bool {
    e.chain().any(closed)
}

/// `e` as an error in the connection.
pub fn lost(e: impl Into<anyhow::Error>) -> anyhow::Error {
    let e = e.into();
    if hung_up(&e) {
        // How it ended shows nowhere else. Not at `info`: computers that
        // are looked for every few seconds can end each try like this.
        tracing::debug!("the other computer closed the connection: {e:#}");
    }
    anyhow::Error::new(Disconnected(e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;

    #[test]
    fn an_error_keeps_its_place_and_its_words_under_context() {
        let there = Err::<(), _>(on_peer("Could not read /dev/app: Permission denied"));
        let there = there.context("Comparing app").unwrap_err();
        assert_eq!(Place::of(&there), Place::Peer);
        assert_eq!(
            format!("{there:#}"),
            "Comparing app: Could not read /dev/app: Permission denied"
        );

        let io = std::io::Error::from(std::io::ErrorKind::UnexpectedEof);
        let cut = Err::<(), _>(anyhow::Error::from(io).context("reading the answer"));
        let cut = cut.map_err(lost).context("Sending a.txt").unwrap_err();
        assert_eq!(Place::of(&cut), Place::Connection);
        assert_eq!(
            format!("{cut:#}"),
            "Sending a.txt: reading the answer: The other computer closed the connection"
        );

        let here = anyhow::anyhow!("Could not read /dev/app: Permission denied");
        assert_eq!(Place::of(&here), Place::Here);
    }

    #[test]
    fn a_closed_connection_reads_the_same_whoever_noticed() {
        use std::io::{Error, ErrorKind};
        let tls = "peer closed connection without sending TLS close_notify: https://docs.rs/rustls";
        for io in [
            Error::new(ErrorKind::UnexpectedEof, tls),
            ErrorKind::ConnectionReset.into(),
            ErrorKind::ConnectionAborted.into(),
            ErrorKind::BrokenPipe.into(),
        ] {
            let said = lost(io).to_string();
            assert_eq!(said, "The other computer closed the connection");
        }
        // What else went wrong keeps its words.
        assert_eq!(lost(Error::other("no route")).to_string(), "no route");
    }
}
