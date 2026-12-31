//! The tests of whole app cores on 127.0.0.1, driven through actions.
//!
//! One program: each file straight in `tests/` is linked into a program of
//! its own, at some 80 MB.

#[path = "../chain_support/mod.rs"]
mod chain_support;
#[path = "../core_support/mod.rs"]
mod core_support;

mod actions;
mod agent_start;
mod chain_copies;
mod chain_tasks;
mod chain_two;
mod command_line;
mod failures;
mod listed;
mod listed_sides;
mod listed_stale;
mod pair_again;
mod relay;
mod watch;
