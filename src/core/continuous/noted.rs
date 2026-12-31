//! Which continuous pushes and pulls are on, in `continuous.json`: none goes
//! on after the app closed, be it for an update, and the next start says so.
//! Its user would otherwise take it for on.

use super::facts::Facts;
use crate::core::Core;
use crate::model::Direction;
use crate::store::write_atomic;
use crate::transfer::continuous::Order;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

const FILE: &str = "continuous.json";

/// By name: the project or the computer may be gone by then.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Noted {
    id: Uuid,
    project: String,
    computer: String,
    direction: Direction,
}

impl Core {
    fn noted_file(&self) -> PathBuf {
        self.shared.store.root().join(FILE)
    }

    pub(super) fn note_on(&self, order: &Order, facts: &Facts) {
        let one = Noted {
            id: order.id,
            project: facts.project.clone(),
            computer: facts.peer.clone(),
            direction: order.direction,
        };
        self.change_noted(|all| all.push(one));
    }

    pub(super) fn forget_noted(&self, id: Uuid) {
        self.change_noted(|all| all.retain(|n| n.id != id));
    }

    fn change_noted(&self, f: impl FnOnce(&mut Vec<Noted>)) {
        let mut all = crate::core::lock(&self.continuous.noted);
        let before = all.len();
        f(&mut all);
        if all.len() == before {
            return;
        }
        let file = self.noted_file();
        let saved = match all.is_empty() {
            true => std::fs::remove_file(&file),
            false => serde_json::to_vec_pretty(&*all)
                .map_err(std::io::Error::from)
                .and_then(|bytes| write_atomic(&file, &bytes)),
        };
        if let Err(e) = saved {
            tracing::warn!("could not note which continuous transfers are on: {e}");
        }
    }

    /// Says which ones ended with the app when it last closed.
    pub(in crate::core) fn say_which_stopped(&self) {
        let file = self.noted_file();
        let Ok(bytes) = std::fs::read(&file) else {
            return;
        };
        let _ = std::fs::remove_file(&file);
        if let Ok(all) = serde_json::from_slice::<Vec<Noted>>(&bytes)
            && let Some(said) = stopped(&all)
        {
            self.ui.warn(said);
        }
    }
}

/// In one line, however many there were.
fn stopped(all: &[Noted]) -> Option<String> {
    let one = |n: &Noted| match n.direction {
        Direction::Push => format!("push of `{}` to {}", n.project, n.computer),
        Direction::Pull => format!("pull of `{}` from {}", n.project, n.computer),
    };
    let closed = "stopped when Project Transfer closed";
    Some(match all {
        [] => return None,
        [n] => format!("The continuous {} {closed}. Run it again to go on.", one(n)),
        all => {
            let each: Vec<_> = all.iter().map(one).collect();
            format!(
                "{} continuous transfers {closed}: the {}. Run them again to go on.",
                all.len(),
                each.join(", the ")
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line_says_which_ones_stopped() {
        let one = |project: &str, computer: &str, direction| Noted {
            id: Uuid::nil(),
            project: project.into(),
            computer: computer.into(),
            direction,
        };
        assert_eq!(stopped(&[]), None);
        let push = one("garden", "Pad", Direction::Push);
        assert_eq!(
            stopped(std::slice::from_ref(&push)).unwrap(),
            "The continuous push of `garden` to Pad stopped when Project Transfer closed. Run it \
             again to go on."
        );
        let pull = one("notes", "Desk", Direction::Pull);
        assert_eq!(
            stopped(&[push, pull]).unwrap(),
            "2 continuous transfers stopped when Project Transfer closed: the push of `garden` to \
             Pad, the pull of `notes` from Desk. Run them again to go on."
        );
    }
}
