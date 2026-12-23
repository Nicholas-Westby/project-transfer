//! What a step of a chain prints, on its way to the computer that asked
//! for the chain.

use crate::commands::CommandOutput;
use tokio::sync::mpsc;

/// Passes what a step prints on to the computer that asked for the chain.
/// A step can end in the middle of a line, and what comes next, of the
/// chain or of another step, starts a line of its own: so a piece without a
/// line end is kept until it is known whether more of its line follows.
pub(super) struct Pieces {
    to: Option<mpsc::Sender<CommandOutput>>,
    /// Kept from the output, and from the error output.
    kept: [Option<String>; 2],
}

impl Pieces {
    pub(super) fn to(to: Option<mpsc::Sender<CommandOutput>>) -> Pieces {
        Pieces {
            to,
            kept: [None, None],
        }
    }

    pub(super) fn pass(&mut self, out: &CommandOutput) {
        let Some(to) = &self.to else { return };
        // An asker that left is no reason to stop reading: the chain is
        // being stopped, and this computer still shows it.
        let put = |stderr, text, open| {
            let _ = to.blocking_send(CommandOutput::Line { stderr, text, open });
        };
        match out {
            CommandOutput::Line { stderr, text, open } => {
                let kept = &mut self.kept[usize::from(*stderr)];
                if let Some(before) = kept.take() {
                    put(*stderr, before, true);
                }
                match open {
                    true => *kept = Some(text.clone()),
                    false => put(*stderr, text.clone(), false),
                }
            }
            _ => {
                for (stderr, kept) in [false, true].into_iter().zip(&mut self.kept) {
                    if let Some(last) = kept.take() {
                        put(stderr, last, false);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "chain_pieces_tests.rs"]
mod tests;
