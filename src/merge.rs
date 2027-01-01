//! Merging of a project's command list between two computers.

use crate::input_types::TypedInput;
use crate::model::{Command, CommandId, SharedCommand};
use crate::remote_commands::{from_peer, kept_here};
use std::collections::HashMap;

/// Union by id; the copy that `replaces` the other wins, and otherwise a tie
/// keeps the local copy. Run hashes, rate limits and permission to run
/// commands always come from the local side. Only this computer's user
/// changes a command kept here for other computers to run.
pub fn merge_commands(local: &[Command], remote: &[Command]) -> Vec<Command> {
    let mut by_id: HashMap<CommandId, Command> = local.iter().map(|c| (c.id, c.clone())).collect();
    for r in remote {
        match by_id.get_mut(&r.id) {
            Some(mine) if kept_here(mine) => {}
            Some(mine) if replaces(r.version(), mine.version()) => {
                let hash = mine.last_run_hash.take();
                *mine = Command {
                    confirm: mine.confirm,
                    minimum_s: mine.minimum_s,
                    last_run_hash: hash,
                    ..from_peer(r)
                };
            }
            Some(_) => {}
            None => {
                by_id.insert(r.id, from_peer(r));
            }
        }
    }
    let mut merged: Vec<Command> = by_id.into_values().collect();
    merged.sort_by(|a, b| a.label.cmp(&b.label).then(a.id.cmp(&b.id)));
    merged
}

/// What decides between two copies of a command: the stamp of its last
/// edit, then what an older version of the app drops from a command on
/// its way through, the types of its inputs and its description.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    at_ms: i64,
    typed: bool,
    described: bool,
}

impl Version {
    pub fn new(at_ms: i64, description: &str, types: &[TypedInput]) -> Version {
        Version {
            at_ms,
            typed: !types.is_empty(),
            described: !description.is_empty(),
        }
    }
}

impl Command {
    pub fn version(&self) -> Version {
        Version::new(self.updated_at_ms, &self.description, &self.input_types)
    }
}

impl SharedCommand {
    pub fn version(&self) -> Version {
        Version::new(self.updated_at_ms, &self.description, &self.input_types)
    }
}

/// Whether the other computer's copy of a command replaces this one's: it
/// is a newer edit, or the same edit with something an older version of
/// the app dropped on its way here. Every edit is stamped after the one it
/// replaces, so only that can give one stamp two contents; taking the
/// fuller one lets the computers agree. A version that keeps types keeps
/// descriptions too, so the fuller of two copies is always the same one.
pub fn replaces(theirs: Version, mine: Version) -> bool {
    theirs > mine
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input_types::InputType;
    use crate::model::Os;
    use crate::shared_commands::merge_shared;
    use uuid::Uuid;

    fn cmd(id: Uuid, label: &str, at: i64) -> Command {
        Command {
            id,
            label: label.into(),
            line: format!("run {label}"),
            description: String::new(),
            input_types: Vec::new(),
            created_on: Os::MacOs,
            updated_at_ms: at,
            deleted: false,
            chain: None,
            confirm: false,
            minimum_s: None,
            last_run_hash: None,
            linked_to: None,
            remote: None,
        }
    }

    #[test]
    fn adds_from_remote_sorted_by_label() {
        let a = cmd(Uuid::new_v4(), "b", 1);
        let b = cmd(Uuid::new_v4(), "a", 1);
        let m = merge_commands(std::slice::from_ref(&a), std::slice::from_ref(&b));
        assert_eq!(m, vec![b, a]);
    }

    #[test]
    fn delete_spreads_and_is_kept() {
        let id = Uuid::new_v4();
        let local = cmd(id, "x", 1);
        let mut remote = cmd(id, "x", 2);
        remote.deleted = true;
        let m = merge_commands(&[local], &[remote]);
        assert_eq!(m.len(), 1);
        assert!(m[0].deleted);
    }

    #[test]
    fn newer_edit_wins_both_ways() {
        let id = Uuid::new_v4();
        let old = cmd(id, "old", 1);
        let new = cmd(id, "new", 2);
        assert_eq!(
            merge_commands(std::slice::from_ref(&old), std::slice::from_ref(&new))[0].label,
            "new"
        );
        assert_eq!(merge_commands(&[new], &[old])[0].label, "new");
    }

    #[test]
    fn tie_keeps_local() {
        let id = Uuid::new_v4();
        let m = merge_commands(&[cmd(id, "mine", 5)], &[cmd(id, "theirs", 5)]);
        assert_eq!(m[0].label, "mine");
    }

    #[test]
    fn a_tie_takes_the_description_an_older_version_dropped() {
        let id = Uuid::new_v4();
        let dropped = cmd(id, "x", 5);
        let mut kept = cmd(id, "x", 5);
        kept.description = "Builds the app".into();
        for (mine, theirs) in [(&dropped, &kept), (&kept, &dropped)] {
            let m = merge_commands(std::slice::from_ref(mine), std::slice::from_ref(theirs));
            assert_eq!(m[0].description, "Builds the app");
        }
    }

    #[test]
    fn a_tie_takes_the_types_an_older_version_dropped() {
        let id = Uuid::new_v4();
        let dropped = cmd(id, "x", 5);
        let mut kept = cmd(id, "x", 5);
        kept.input_types = vec![TypedInput {
            var: "INPUT_COUNT".into(),
            kind: InputType::builtin("integer"),
        }];
        for (mine, theirs) in [(&dropped, &kept), (&kept, &dropped)] {
            let m = merge_commands(std::slice::from_ref(mine), std::slice::from_ref(theirs));
            assert_eq!(m[0].input_types, kept.input_types);
        }
        // A copy that lost only its types still has less than one with both.
        let mut described = cmd(id, "x", 5);
        described.description = "Counts".into();
        let mut full = described.clone();
        full.input_types = kept.input_types.clone();
        for (mine, theirs) in [(&described, &full), (&full, &described)] {
            let m = merge_commands(std::slice::from_ref(mine), std::slice::from_ref(theirs));
            assert_eq!(m[0], full);
        }
        // A newer edit that took the types away still wins.
        let untyped = cmd(id, "x", 6);
        let m = merge_commands(std::slice::from_ref(&full), std::slice::from_ref(&untyped));
        assert!(m[0].input_types.is_empty());
    }

    #[test]
    fn shared_commands_settle_on_the_description_too() {
        let shared = |description: &str| SharedCommand {
            local: None,
            id: Uuid::nil(),
            label: "Release".into(),
            line: "./release.sh".into(),
            description: description.into(),
            input_types: Vec::new(),
            created_on: Os::MacOs,
            updated_at_ms: 5,
            deleted: false,
        };
        let (dropped, kept) = (shared(""), shared("Tags a release"));
        for (mine, theirs) in [(&dropped, &kept), (&kept, &dropped)] {
            let m = merge_shared(std::slice::from_ref(mine), std::slice::from_ref(theirs));
            assert_eq!(m[0].description, "Tags a release");
        }
    }

    /// Kept here for another computer to run, with the stamp of an edit
    /// made at `at`.
    fn kept(id: Uuid, label: &str, at: i64) -> Command {
        let mut c = cmd(id, label, at);
        crate::remote_commands::allow(&mut c, &[Uuid::from_u128(7)], at);
        c
    }

    #[test]
    fn a_command_kept_here_is_never_replaced_by_another_computers_copy() {
        let id = Uuid::new_v4();
        let mine = kept(id, "token", 5);
        // However new the other computer says its copy or its deletion is.
        let mut gone = cmd(id, "token", 9_000);
        gone.deleted = true;
        for theirs in [cmd(id, "run anything", 9_000), gone] {
            let m = merge_commands(std::slice::from_ref(&mine), &[theirs]);
            assert_eq!(m, std::slice::from_ref(&mine));
        }
    }

    #[test]
    fn another_computers_copy_never_says_who_may_run_it_here() {
        let (known, new) = (Uuid::new_v4(), Uuid::new_v4());
        let m = merge_commands(
            &[cmd(known, "build", 1)],
            &[kept(known, "anything", 2), kept(new, "more", 2)],
        );
        assert_eq!(m.len(), 2);
        for c in m {
            assert_eq!(c.remote, None, "{}", c.label);
            assert!(!c.deleted, "{}", c.label);
        }
    }

    #[test]
    fn local_run_hash_confirmation_and_rate_limit_are_preserved() {
        let id = Uuid::new_v4();
        let mut local = cmd(id, "x", 1);
        local.last_run_hash = Some("abc".into());
        local.confirm = true;
        local.minimum_s = std::num::NonZeroU32::new(120);
        let mut remote = cmd(id, "y", 9);
        remote.last_run_hash = Some("zzz".into());
        remote.minimum_s = std::num::NonZeroU32::new(1);
        let m = merge_commands(&[local], &[remote]);
        assert_eq!(m[0].label, "y");
        assert_eq!(m[0].last_run_hash.as_deref(), Some("abc"));
        assert!(m[0].confirm);
        assert_eq!(m[0].minimum_s, std::num::NonZeroU32::new(120));
        let m = merge_commands(&[], &m);
        assert_eq!(m[0].minimum_s, None);
        assert!(!m[0].confirm);
        assert_eq!(m[0].last_run_hash, None);
    }
}
