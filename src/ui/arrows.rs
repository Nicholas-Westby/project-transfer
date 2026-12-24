//! The arrow keys in a group of choices: a row of them, the theme cards,
//! radio buttons. Each moves the keyboard to the nearest one that way
//! and, at the group's edge, does nothing; Tab is the way out. egui alone
//! takes it to whatever control lies nearest that way, in the group or
//! out of it. A menu needs none of this: egui keeps the arrows in it.

use egui::{Context, Event, FocusDirection, Id, Key, Rect, Ui};

/// Draws `add` as one group to the arrow keys: the controls it makes that
/// take the keyboard. Not round a text field, whose arrows are its own.
pub fn group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let layer = ui.layer_id();
    let made = ui
        .ctx()
        .viewport(|v| v.this_pass.widgets.get_layer(layer).count());
    let inner = add(ui);
    let members: Vec<(Id, Rect)> = ui.ctx().viewport(|v| {
        let new = v.this_pass.widgets.get_layer(layer).skip(made);
        let stops = new.filter(|w| w.enabled && w.sense.is_focusable());
        stops.map(|w| (w.id, w.rect)).collect()
    });
    among(ui.ctx(), &members);
    inner
}

/// A row of choices, one group to the arrow keys. It goes on under itself
/// where there is no room for all of them.
pub fn row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    group(ui, |ui| ui.horizontal_wrapped(add).inner)
}

/// Moves the keyboard by this frame's arrow keys among `members`, given
/// in reading order, while one of them has it.
pub fn among(ctx: &Context, members: &[(Id, Rect)]) {
    let focused = ctx.memory(|m| m.focused());
    let Some(at) = members.iter().position(|(id, _)| Some(*id) == focused) else {
        return;
    };
    let keys = arrows(ctx);
    if keys.is_empty() {
        return;
    }
    let rows = rows(members);
    let to = keys
        .into_iter()
        .fold(at, |at, key| step(members, &rows, at, key));
    ctx.memory_mut(|m| {
        // Or egui moves it by its own reckoning as the frame ends.
        m.move_focus(FocusDirection::None);
        if to != at {
            m.request_focus(members[to].0);
        }
    });
    ctx.request_repaint();
}

/// The arrows pressed this frame with nothing held. None if Tab was too:
/// egui moves the keyboard for that.
fn arrows(ctx: &Context) -> Vec<Key> {
    ctx.input(|i| {
        let mut keys = Vec::new();
        for e in &i.events {
            if let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = e
            {
                match key {
                    Key::Tab => return Vec::new(),
                    Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight
                        if modifiers.is_none() =>
                    {
                        keys.push(*key)
                    }
                    _ => {}
                }
            }
        }
        keys
    })
}

/// The members on each row: a member starts a row unless it is level with
/// the one before.
fn rows(members: &[(Id, Rect)]) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for (i, (_, rect)) in members.iter().enumerate() {
        let level = |row: &Vec<usize>| {
            let last = members[row[row.len() - 1]].1;
            last.y_range().contains(rect.center().y)
        };
        match rows.last_mut() {
            Some(row) if level(row) => row.push(i),
            _ => rows.push(vec![i]),
        }
    }
    rows
}

/// Where `key` takes the keyboard from member `at`: the next one along its
/// row, or on the row above or below the one nearest across. Where there
/// is none, it stays.
fn step(members: &[(Id, Rect)], rows: &[Vec<usize>], at: usize, key: Key) -> usize {
    let r = rows.iter().position(|row| row.contains(&at)).unwrap_or(0);
    let c = rows[r].iter().position(|&i| i == at).unwrap_or(0);
    let x = members[at].1.center().x;
    let off = |i: &usize| (members[*i].1.center().x - x).abs();
    let nearest = |row: &Vec<usize>| row.iter().copied().min_by(|a, b| off(a).total_cmp(&off(b)));
    let to = match key {
        Key::ArrowLeft => c.checked_sub(1).map(|c| rows[r][c]),
        Key::ArrowRight => rows[r].get(c + 1).copied(),
        Key::ArrowUp => r.checked_sub(1).and_then(|r| nearest(&rows[r])),
        Key::ArrowDown => rows.get(r + 1).and_then(nearest),
        _ => None,
    };
    to.unwrap_or(at)
}

#[cfg(test)]
#[path = "arrows_tests.rs"]
mod tests;
