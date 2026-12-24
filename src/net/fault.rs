//! Where an error happened: on this computer, on the other one, or in the
//! connection between them. Errors say so by their type, as their words
//! often can't: a folder kept at the same path on both computers fails to
//! read with the same words on either.

use super::client::NotThePairedComputer;
use super::older::OlderVersion;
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

/// A connection that failed, in the words of its error.
#[derive(Debug)]
pub struct Disconnected(anyhow::Error);

impl fmt::Display for Disconnected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Always the whole chain: an error shown with `{:#}` shows each
        // cause plainly, and this one keeps its causes inside.
        write!(f, "{:#}", self.0)
    }
}

impl std::error::Error for Disconnected {}

/// `e` as an error in the connection.
pub fn lost(e: impl Into<anyhow::Error>) -> anyhow::Error {
    anyhow::Error::new(Disconnected(e.into()))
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
            "Sending a.txt: reading the answer: unexpected end of file"
        );

        let here = anyhow::anyhow!("Could not read /dev/app: Permission denied");
        assert_eq!(Place::of(&here), Place::Here);
    }
}
