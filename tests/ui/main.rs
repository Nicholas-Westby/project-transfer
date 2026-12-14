//! The window's tests, driven through egui_kittest.
//!
//! One program: each file straight in `tests/` is linked into a program of
//! its own, at some 80 MB.

#[path = "../chain_support/mod.rs"]
mod chain_support;
#[path = "../ui_support/mod.rs"]
mod ui_support;

mod announce;
mod batch;
mod batch_ignore;
mod chains;
mod chains_remote;
mod changes;
mod choice_arrows;
mod colour_cues;
mod command_descriptions;
mod commands;
mod corners;
mod description;
mod details;
mod dock;
mod doodles;
mod file_inputs;
mod focus_marks;
mod frame_cost;
mod frame_time;
mod held_keys;
mod help;
mod ignore;
mod inputs;
mod layout;
mod lint;
mod list_edge;
mod list_edge_keys;
mod list_names;
mod list_width;
mod menus;
mod notifications;
mod order;
mod page_keys;
mod pair_again;
mod pair_time;
mod pairing;
mod parts;
mod patterns;
mod preview_ignore_keys;
mod preview_keys;
mod preview_names;
mod proposals;
mod proposals_chains;
mod proposals_keys;
mod proposals_long;
mod proposals_race;
mod proposals_text;
mod pull_files;
mod pull_offer;
mod readme_shot;
mod remote;
mod remote_caution;
mod remote_only;
mod remote_runs;
mod scripts;
mod scroll_keys;
mod sheet_focus;
mod sheet_stack;
mod small_windows;
mod sync;
mod tab_order;
mod targets;
mod text_size;
mod theme_picker;
mod tips;
mod transfer;
mod typed_inputs;
mod typed_local;
mod typed_remote;
mod types_settings;
mod untick;
mod update;
mod viewer;
mod viewer_differences;
mod window;
mod words;
