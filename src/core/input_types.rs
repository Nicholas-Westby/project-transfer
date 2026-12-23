//! The types of input this computer's user makes in Settings. A command
//! carries the whole of each type it uses, so that any computer can check
//! its values; saving a type here brings every command on this computer
//! that uses it in step, stamped as an edit so the change travels on.

use super::Core;
use super::chain_save::linked;
use crate::chain;
use crate::input_types::{CustomType, InputType, MAX_CUSTOM_TYPES, TypedInput};
use crate::model::{Project, SharedCommand};
use crate::shared_commands::stamp_after;
use crate::transfer::commands::update_commands;
use crate::transfer::projects::now_ms;
use anyhow::bail;

const NOT_SAVED: &str = "The input types were not saved.";

impl Core {
    pub(super) async fn set_input_types(&self, types: Vec<CustomType>) -> anyhow::Result<()> {
        let types: Vec<CustomType> = types.iter().map(CustomType::tidied).collect();
        if types.len() > MAX_CUSTOM_TYPES {
            bail!("{NOT_SAVED} There are more than {MAX_CUSTOM_TYPES} of them. Remove some.");
        }
        let before = self.shared.settings.read().await.input_types.clone();
        for (i, t) in types.iter().enumerate() {
            if types[..i].iter().any(|o| o.id == t.id) {
                bail!("{NOT_SAVED} “{}” is listed twice. Remove one.", t.name);
            }
            // The app may have got a type of that name since it was saved,
            // which is no reason to keep the others from being saved.
            if before.contains(t) {
                continue;
            }
            // The editor shows every flaw where it is fixed; this is for a
            // list that came some other way.
            if let Some(p) = t.problems(&types).into_iter().next() {
                bail!("{NOT_SAVED} “{}”: {p}", t.name);
            }
        }
        let saved = before != types;
        if saved {
            let next = types.clone();
            self.update_settings(|s| s.input_types = next).await?;
        }
        // Also when nothing was saved: a command can have come back from
        // another computer with an older copy of a type.
        let now = now_ms();
        let moved = update_commands(&self.shared, |all, library| {
            Ok(follow(all, library, &types, now))
        })
        .await?;
        if moved > 0 {
            self.sync_projects().await;
        }
        let follow = match moved {
            0 => String::new(),
            1 => " 1 command that uses them now holds its values to the new ones.".to_string(),
            n => format!(" {n} commands that use them now hold their values to the new ones."),
        };
        if saved || moved > 0 {
            self.ui.info(format!("Saved the input types.{follow}"));
        }
        Ok(())
    }
}

/// Gives every command that uses one of `types` the type as it is now, and
/// says how many changed. A linked command follows its shared command, so
/// only that one is changed and counted for all the commands linked to it.
fn follow(
    all: &mut [Project],
    library: &mut [SharedCommand],
    types: &[CustomType],
    now_ms: i64,
) -> usize {
    let mut moved = 0;
    for s in library.iter_mut().filter(|s| !s.deleted) {
        let was = chain::text_hash(&s.line, &s.input_types);
        if retype(&mut s.input_types, types) {
            s.updated_at_ms = stamp_after(s.updated_at_ms, now_ms);
            moved += 1;
            let now = chain::text_hash(&s.line, &s.input_types);
            chain::text_edited(all, linked(s.id), Some(&was), &now);
        }
    }
    for p in all {
        moved += follow_project(p, types, now_ms);
    }
    moved
}

fn follow_project(p: &mut Project, types: &[CustomType], now_ms: i64) -> usize {
    let mut retyped = Vec::new();
    let commands = p.commands.iter_mut();
    for c in commands.filter(|c| !c.deleted && c.linked_to.is_none()) {
        let was = chain::text_hash(&c.line, &c.input_types);
        if retype(&mut c.input_types, types) {
            c.updated_at_ms = stamp_after(c.updated_at_ms, now_ms);
            let now = chain::text_hash(&c.line, &c.input_types);
            retyped.push((c.id, was, now));
        }
    }
    // A chain that had the command's text allowed goes on with the types
    // its user just gave it, and one that waits for them to look it over
    // still does.
    for (id, was, now) in &retyped {
        chain::text_edited(std::slice::from_mut(p), |c| c.id == *id, Some(was), now);
    }
    retyped.len()
}

/// Whether any of a command's types was an older copy of one of `types`.
fn retype(used: &mut [TypedInput], types: &[CustomType]) -> bool {
    let mut changed = false;
    for input in used {
        let InputType::Custom(copy) = input.kind.base() else {
            continue;
        };
        if let Some(now) = types.iter().find(|t| t.id == copy.id && *t != copy) {
            input.kind = input.kind.with_base(InputType::Custom(now.clone()));
            changed = true;
        }
    }
    changed
}
