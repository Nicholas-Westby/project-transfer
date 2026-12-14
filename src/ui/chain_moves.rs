//! Moving the steps of a chain about in its editor. A step goes one line
//! at a time through the list as it reads, so it enters a group it meets
//! and leaves one at its end. A group changes places with what is next to
//! it, and leaves the group it is in at either end.

use super::chain_editor::Path;
use crate::chain::{Chain, Item, When};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Up,
    Down,
}

impl Way {
    pub(super) fn other(self) -> Way {
        match self {
            Way::Up => Way::Down,
            Way::Down => Way::Up,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Edit {
    Move(Path, Way),
    Remove(Path),
}

impl Edit {
    /// Where an unfinished field went after this edit. The moved step
    /// takes its descendants along. Its old and new neighbours shift
    /// when the step is taken out and put back.
    pub(super) fn relocate(&self, mut path: Path, now: Option<&Path>) -> Option<Path> {
        let (from, to) = match self {
            Edit::Remove(from) => (from, None),
            Edit::Move(from, _) => (from, now),
        };
        if let Some(rest) = path.strip_prefix(from.as_slice()) {
            return Some([to?.as_slice(), rest].concat());
        }
        let (&old, parent) = from.split_last()?;
        if path.starts_with(parent)
            && let Some(at) = path.get_mut(parent.len())
            && *at > old
        {
            *at -= 1;
        }
        if let Some((&new, parent)) = to.and_then(|p| p.split_last())
            && path.starts_with(parent)
            && let Some(at) = path.get_mut(parent.len())
            && *at >= new
        {
            *at += 1;
        }
        Some(path)
    }
}

/// The steps of the group at `path`, or of the chain itself for an empty
/// one.
fn list<'a>(chain: &'a Chain, path: &[usize]) -> Option<&'a [Item]> {
    let mut steps = &chain.steps;
    for n in path {
        let Item::Group(g) = steps.get(*n)? else {
            return None;
        };
        steps = &g.steps;
    }
    Some(steps)
}

fn list_mut<'a>(chain: &'a mut Chain, path: &[usize]) -> Option<&'a mut Vec<Item>> {
    let mut steps = &mut chain.steps;
    for n in path {
        let Item::Group(g) = steps.get_mut(*n)? else {
            return None;
        };
        steps = &mut g.steps;
    }
    Some(steps)
}

/// Where the step at `path` goes from there, once it is taken out; None
/// where the list ends.
pub(super) fn target(chain: &Chain, path: &[usize], way: Way) -> Option<Path> {
    let (n, within) = path.split_last()?;
    let steps = list(chain, within)?;
    let is_group = steps.get(*n)?.is_group();
    let next = match way {
        Way::Up => n.checked_sub(1),
        Way::Down => Some(n + 1).filter(|next| *next < steps.len()),
    };
    let mut to = within.to_vec();
    let Some(next) = next else {
        // Out of its group, and past it when going down.
        let group = to.last_mut()?;
        *group += usize::from(way == Way::Down);
        return Some(to);
    };
    match (&steps[next], way) {
        (Item::Group(g), Way::Up) if !is_group => to.extend([next, g.steps.len()]),
        // The group has moved up one by then.
        (Item::Group(_), Way::Down) if !is_group => to.extend([*n, 0]),
        _ => to.push(next),
    }
    Some(to)
}

/// Does `edit`, and says where a step that moved is now, or what is next to
/// the place of one that was removed: what came after it, or else before.
pub(super) fn apply(chain: &mut Chain, edit: &Edit) -> Option<Path> {
    // The first step of a list shows no condition, as it always runs. One
    // that gets steps before it starts with the safe choice.
    firsts(&mut chain.steps, When::AllPassed);
    let now = match edit {
        Edit::Move(path, way) => moved(chain, path, *way),
        Edit::Remove(path) => {
            take(chain, path);
            beside(chain, path)
        }
    };
    firsts(&mut chain.steps, When::Always);
    now
}

fn beside(chain: &Chain, path: &[usize]) -> Option<Path> {
    let (n, within) = path.split_last()?;
    let last = list(chain, within)?.len().checked_sub(1)?;
    Some([within, &[last.min(*n)]].concat())
}

fn moved(chain: &mut Chain, path: &[usize], way: Way) -> Option<Path> {
    let to = target(chain, path, way)?;
    let item = take(chain, path)?;
    let (n, within) = to.split_last()?;
    list_mut(chain, within)?.insert(*n, item);
    Some(to)
}

fn take(chain: &mut Chain, path: &[usize]) -> Option<Item> {
    let (n, within) = path.split_last()?;
    let steps = list_mut(chain, within)?;
    (*n < steps.len()).then(|| steps.remove(*n))
}

fn firsts(steps: &mut [Item], when: When) {
    if let Some(first) = steps.first_mut() {
        *first.when_mut() = when;
    }
    for item in steps {
        if let Item::Group(g) = item {
            firsts(&mut g.steps, when);
        }
    }
}

#[cfg(test)]
#[path = "chain_moves_tests.rs"]
mod tests;
