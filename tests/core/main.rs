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
mod cancelled;
mod chain_copies;
mod chain_meanwhile;
mod chain_tasks;
mod chain_turns;
mod chain_two;
mod command_line;
mod continuous;
mod continuous_away;
mod continuous_both;
mod continuous_drives;
mod continuous_ends;
mod continuous_folders;
mod continuous_grants;
mod continuous_held;
mod continuous_lets_go;
mod continuous_names;
mod continuous_put_back;
mod continuous_quit;
mod continuous_speed;
mod continuous_stopped;
mod continuous_stops;
mod continuous_there;
mod continuous_times;
mod continuous_turns;
mod continuous_waits;
mod failures;
mod listed;
mod listed_sides;
mod listed_stale;
mod pair_again;
mod pair_both;
mod relay;
mod watch;
