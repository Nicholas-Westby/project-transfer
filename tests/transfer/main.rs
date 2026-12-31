//! The tests of transfers between two instances on 127.0.0.1. The two that
//! need a process of their own are beside this folder.
//!
//! One program: each file straight in `tests/` is linked into a program of
//! its own, at some 80 MB.

#[path = "../support/mod.rs"]
mod support;

mod case;
mod check;
mod chosen;
mod conditions;
mod description;
mod exec;
mod hangs;
mod ignored;
mod ignored_requests;
mod names;
mod paths;
mod pipes;
mod push_pull;
mod recovery;
mod safety;
mod spelling;
mod sync;
mod times;
mod untick;
