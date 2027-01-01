//! What paired computers propose, for this computer's user to accept or
//! reject (`proposals`): one proposal at a time in a sheet nobody here
//! asked for (`sheet`), each item in full (`item`, `parts`, `text`), and
//! the Settings that go with it (`settings`).

mod accept;
pub use accept::pressed;
mod batch;
mod chain;
mod command;
mod item;
mod options;
pub(super) mod parts;
mod project;
mod review;
mod revise;
mod rows;
mod rules;
mod seen;
pub mod settings;
mod sheet;
pub(super) mod text;
mod told;
mod went;
mod words;

pub use seen::Seen;
