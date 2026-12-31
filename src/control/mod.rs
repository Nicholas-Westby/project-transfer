//! The control API: other programs on this computer ask this app, over
//! HTTP on the loopback address, which commands paired computers run for
//! it, and to run one and hand back what it printed.

pub mod access;
pub mod brief;
mod chains;
mod collected;
pub mod commands;
pub mod compare_body;
pub mod compare_pick;
pub mod compare_said;
pub mod ends;
pub mod groups_there;
pub mod help;
pub mod http;
pub mod ignores_there;
mod inputs;
pub mod job;
pub mod projects;
pub mod proposal_body;
pub mod proposal_find;
mod proposal_inputs;
mod proposal_item;
mod proposal_moves;
mod proposal_options;
pub mod proposal_said;
mod proposal_sent;
pub mod proposal_steps;
pub mod pull;
mod pull_notes;
mod pull_places;
mod pull_plan;
mod pull_said;
pub mod query;
pub mod run;
pub mod run_files;
pub mod transfer_body;
pub mod transfer_pick;
