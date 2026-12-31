//! Continuous pushes and pulls: one project's files go one way as they
//! change, until its user stops it. Each goes on by itself (`session`), a
//! pass at a time (`transfer::continuous`) and one pass at a time over all
//! of them, and gives way to every transfer that this computer's user or a
//! program starts (`core::aside`). None starts by itself, with the app neither.
//! The ones that other computers have on with this one are in `theirs`.

mod command;
mod desk;
mod facts;
mod hold;
mod noted;
mod pace;
mod plan;
mod report;
mod session;
mod state;
mod theirs;
mod words;

#[cfg(test)]
mod tests;

pub(super) use desk::Desk;
pub use pace::ContinuousPace;
pub use state::{OnNow, Ongoing};
