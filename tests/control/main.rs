//! The control API's tests, over real HTTP.
//!
//! One program: each file straight in `tests/` is linked into a program of
//! its own, at some 80 MB.

#[path = "../api_support/mod.rs"]
mod api_support;
#[path = "../chain_support/mod.rs"]
mod chain_support;
#[path = "../core_support/mod.rs"]
mod core_support;
#[path = "../proposal_support/mod.rs"]
mod proposal_support;
#[path = "../pull_support/mod.rs"]
mod pull_support;
#[path = "../remote_support/mod.rs"]
mod remote_support;
#[path = "../support/mod.rs"]
mod support;

mod access;
mod brief;
mod chain_tasks;
mod chains;
mod chains_elsewhere;
mod compare;
mod compare_command;
mod ends;
mod environment;
mod events;
mod file_revision;
mod groups;
mod groups_nested;
mod groups_there;
mod names;
mod notifications;
mod output;
mod private;
mod proposals;
mod proposals_ends;
mod proposals_guard;
mod proposals_limits;
mod proposals_required;
mod proposed_elsewhere;
mod proposed_ignores;
mod proposed_options;
mod proposed_projects;
mod pull;
mod pull_part;
mod pull_places;
mod pull_record;
mod pull_stopped;
mod pull_told;
mod pull_whole;
mod push_part;
mod run;
mod run_time;
mod scratchpad;
mod scratchpad_files;
mod scratchpad_versions;
mod secrets;
mod status;
mod times;
mod transfer;
mod transfer_edges;
mod transfer_events;
mod transfer_files;
mod unapproved;
