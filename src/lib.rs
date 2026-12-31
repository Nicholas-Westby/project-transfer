//! Project Transfer: mirrors project folders between computers on a LAN.
//! Modules are added by later tasks.
pub mod address;
pub mod agent_start;
pub mod backup;
mod cant_open;
pub mod chain;
pub mod cli;
pub mod code_page;
pub mod command_inputs;
pub mod command_text;
pub mod commands;
pub mod control;
pub mod core;
pub mod discovery;
pub mod dock;
pub mod environment;
pub mod gateway;
#[cfg(target_os = "linux")]
mod gtk;
#[cfg(windows)]
mod home_access;
pub mod hosts;
pub mod identity;
pub mod ignore_rules;
pub mod input_types;
pub mod logging;
pub mod manifest;
pub mod merge;
pub mod missing_library;
pub mod model;
#[cfg(any(target_os = "linux", test))]
mod mounts;
pub mod naming;
pub mod nap;
mod narration;
pub mod net;
mod new_file;
pub mod notifications;
pub mod pictures;
pub mod plain;
pub mod processor;
pub mod proposals;
pub mod protocol;
pub mod recovery;
pub mod remote_commands;
pub mod run_files;
pub mod scratchpad;
pub mod secrets;
pub mod shared_commands;
pub mod single_copy;
pub mod sound;
pub mod store;
mod terminal;
pub mod transfer;
pub mod ui;
pub mod units;
pub mod update;
pub mod viewer;
