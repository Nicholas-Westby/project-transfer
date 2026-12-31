//! The tests of commands one computer runs for another.
//!
//! One program: each file straight in `tests/` is linked into a program of
//! its own, at some 80 MB.

#[path = "../api_support/mod.rs"]
mod api_support;
#[path = "../chain_support/mod.rs"]
mod chain_support;
#[path = "../core_support/mod.rs"]
mod core_support;
#[path = "../remote_support/mod.rs"]
mod remote_support;
#[path = "../support/mod.rs"]
mod support;

mod approval;
mod approval_inputs;
mod chains;
mod chains_elsewhere;
mod chains_elsewhere_kept;
mod chains_held;
mod chains_tasks;
mod chains_waits;
mod commands;
mod ends_said;
mod files;
mod history;
mod keep;
mod pair_again;
mod printed;
mod quit;
mod quotes;
mod required;
mod revoke;
mod stall;
mod sync;
mod times;
mod typed;
mod window_pulls;
