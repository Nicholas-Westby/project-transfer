//! Groups by the names a program gives them. One inside another goes by
//! the whole way to it, `Build > Release`, as every list for a program has
//! it, or by its own name where no other group has that.
use super::{CommandOrder, Group, Invalid};
use crate::model::outline::{self, INTO, LEVELS, known_by_way};
use crate::plain;

/// Before a name that is one of the outermost groups' and no other's.
fn outermost(given: &str) -> (&str, bool) {
    let given = given.trim();
    match given.strip_prefix(INTO.trim()) {
        Some(rest) => (rest, true),
        None => (given, false),
    }
}

/// The names in a way to a group, from the outermost.
pub fn parts(given: &str) -> impl Iterator<Item = &str> {
    outermost(given).0.split(INTO.trim()).map(str::trim)
}

/// A name as it was typed, but for its case and the spaces around it.
fn typed(name: &str) -> String {
    known_by_way(outermost(name).0)
}

/// A name as another computer reads it, which had it made plain.
fn read(name: &str) -> String {
    let parts: Vec<_> = parts(name)
        .map(|p| plain::caseless(&plain::group(p)))
        .collect();
    parts.join(INTO)
}

/// The group that `given` names. The window keeps a name as it was typed.
/// Another computer reads it made plain, and names the group by that.
pub fn find(groups: &[Group], given: &str) -> Result<usize, Invalid> {
    let (_, only_outermost) = outermost(given);
    for look in [typed, read] {
        let wanted = look(given);
        let way = |i: &usize| look(&outline::full_name(groups, *i)) == wanted;
        let own = |i: &usize| !only_outermost && look(&groups[*i].name) == wanted;
        for fits in [&way as &dyn Fn(&usize) -> bool, &own] {
            let mut found = (0..groups.len()).filter(fits);
            match (found.next(), found.next()) {
                (None, _) => {}
                (Some(i), None) => return Ok(i),
                _ => {
                    return Err(Invalid::new(
                        409,
                        "Several groups have this name. Name the ones it is in too, as in \
                         `Build > Release`.",
                    ));
                }
            }
        }
    }
    Err(Invalid::new(
        404,
        "No such group. Create it first or check the group name.",
    ))
}

/// How far the way that `given` names is there: the innermost group of it
/// that is, and the names after that one.
pub fn missing<'a>(groups: &[Group], given: &'a str) -> (Option<usize>, Vec<&'a str>) {
    let mut names: Vec<_> = parts(given).collect();
    let mut within = None;
    while !names.is_empty() {
        let beside = outline::children(groups, within);
        // A name of the window's can hold the sign between two names.
        let there = (1..=names.len()).rev().find_map(|n| {
            let name = typed(&names[..n].join(INTO));
            let mut beside = beside.iter();
            let at = beside.find(|i| typed(&groups[**i].name) == name)?;
            Some((*at, n))
        });
        let Some((at, n)) = there else {
            break;
        };
        within = Some(at);
        names.drain(..n);
    }
    (within, names)
}

/// The group that `given` names, made with the ones it is in where they
/// aren't there yet, and whether it was.
pub fn make(order: &mut CommandOrder, given: &str) -> Result<(usize, bool), Invalid> {
    let (mut within, names) = missing(&order.groups, given);
    let made = !names.is_empty();
    for name in names {
        within = Some(add(order, within, valid(name)?)?);
    }
    let at = within.ok_or_else(|| Invalid::new(400, NAME))?;
    Ok((at, made))
}

/// A new group, last in the one at `within` or last of all.
pub fn add(
    order: &mut CommandOrder,
    within: Option<usize>,
    name: String,
) -> Result<usize, Invalid> {
    let depth = within.map_or(0, |i| order.groups[i].depth + 1);
    if depth >= LEVELS {
        return Err(too_deep());
    }
    let at = within.map_or(order.groups.len(), |i| outline::end(&order.groups, i));
    let group = Group {
        name,
        color: order.next_color(),
        depth,
        ..Group::default()
    };
    order.groups.insert(at, group);
    Ok(at)
}

/// How long the name of one group gets.
pub const MAX_NAME: usize = 60;
pub const NAME: &str = "Use 1 to 60 visible characters for a group name.";

pub(super) fn valid(name: &str) -> Result<String, Invalid> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME || plain::name(name) != name {
        return Err(Invalid::new(400, NAME));
    }
    Ok(name.to_string())
}

pub(super) fn too_deep() -> Invalid {
    Invalid::new(
        400,
        format!("A group can't go into itself, and groups go {LEVELS} levels deep at most."),
    )
}
