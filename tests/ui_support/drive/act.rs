//! What a driver does to a copy for one line: the pointer, keys and text
//! go in as the events a window would get, a frame each.

use super::super::pixels;
use super::copy::{Copy, FRAME};
use super::tree;
use super::words::{Ask, Target};
use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, TouchPhase, vec2};
use egui_kittest::kittest::NodeT;
use std::path::Path;
use std::time::{Duration, Instant};

/// Two clicks nearer than this in seconds and in points are a double
/// click to egui, which a line that asks for one click must not make.
const TWICE: (f64, f32) = (0.35, 8.0);

/// Does what `ask` asks of `copy`, and returns what there is to tell.
pub fn run(copy: &mut Copy, ask: Ask, shots: &Path) -> Result<Vec<String>, String> {
    let mut said = Vec::new();
    match ask {
        Ask::Tree(part) => {
            // A frame first: what the core changed since shows only then.
            copy.step(1);
            said = tree::lines(&copy.h, part.as_deref());
            if said.is_empty() {
                said.push("Nothing by that name.".into());
            }
        }
        Ask::Value(Target::At(_)) => return Err("value takes a name, not a point.".into()),
        Ask::Value(Target::Named(name, nth)) => {
            copy.step(1);
            let n = tree::one(&copy.h, &name, nth)?;
            let node = n.accesskit_node();
            said.push(format!(
                "{:?}",
                node.value().or(node.label()).unwrap_or_default()
            ));
        }
        Ask::Click(to) => click(copy, &to, PointerButton::Primary, 1)?,
        Ask::Double(to) => click(copy, &to, PointerButton::Primary, 2)?,
        Ask::Right(to) => click(copy, &to, PointerButton::Secondary, 1)?,
        Ask::Hover(to) => {
            let (at, _) = place(copy, &to)?;
            copy.send(Event::PointerMoved(at));
        }
        Ask::Press(to) => by_reader(copy, &to, |n| n.click_accesskit())?,
        Ask::Focus(to) => by_reader(copy, &to, |n| n.focus())?,
        Ask::Focused => {
            copy.step(1);
            let ppp = copy.h.ctx.pixels_per_point();
            said.push(match tree::focused(&copy.h) {
                Some(n) => tree::line(&n, ppp),
                None => "Nothing has the keyboard.".into(),
            });
            return Ok(said);
        }
        Ask::Type(text) => typed(copy, Event::Text(text))?,
        Ask::Paste(text) => typed(copy, Event::Paste(text))?,
        Ask::Key(held, key) => press(copy, held, key)?,
        Ask::Scroll(right, down) => copy.send(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            // The event says how the content moves, the line how the view does.
            delta: vec2(-right, -down),
            phase: TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        }),
        Ask::Drag(from, to) => drag(copy, from, to),
        Ask::Size(w, h) => {
            copy.h.set_size(vec2(w, h));
        }
        Ask::Scale(scale) => {
            copy.h.set_pixels_per_point(scale);
        }
        Ask::Shot(name) => {
            copy.step(1);
            pixels::one_at_a_time();
            let path = shots.join(format!("{name}.png"));
            let made = std::fs::create_dir_all(shots);
            made.map_err(|e| format!("Could not make {}: {e}", shots.display()))?;
            let picture = copy.h.render()?;
            let saved = picture.save(&path);
            saved.map_err(|e| format!("Could not save {}: {e}", path.display()))?;
            said.push(format!("saved {}", path.display()));
            return Ok(said);
        }
        Ask::Pick(paths) => {
            copy.pick(paths);
            return Ok(said);
        }
        // As many frames as asked and no more: a line that counts them
        // is timing something.
        Ask::Step(frames) => {
            copy.step(frames);
            return Ok(said);
        }
        Ask::Until(name, within) => return wait(copy, &name, within, true).map(|()| said),
        Ask::Gone(name, within) => return wait(copy, &name, within, false).map(|()| said),
    }
    copy.rest();
    Ok(said)
}

/// Where the pointer goes for `to`, and which control that is when it is
/// named. A named control is first scrolled to the middle of the list it
/// is in: one a list cuts off has its place under whatever is drawn
/// there, which a click would then press.
fn place(copy: &mut Copy, to: &Target) -> Result<(Pos2, Option<u64>), String> {
    let (name, nth) = match to {
        Target::At(at) => return Ok((*at, None)),
        Target::Named(name, nth) => (name, *nth),
    };
    copy.step(1);
    let id = {
        let n = tree::one(&copy.h, name, nth)?;
        n.scroll_to_me();
        n.accesskit_node().id()
    };
    // One frame takes the request, and the next lays the list out there.
    copy.step(2);
    let ppp = copy.h.ctx.pixels_per_point();
    let all = tree::all(&copy.h);
    let same = all.iter().find(|n| n.accesskit_node().id() == id);
    let at = same
        .and_then(|n| tree::rect(n, ppp))
        .map(|r| r.center())
        .ok_or_else(|| format!("{name:?} has no place in the window now."))?;
    let widget = same.map(tree::widget);
    match copy.h.ctx.content_rect().contains(at) {
        true => Ok((at, widget)),
        false => Err(format!(
            "{name:?} is outside the window, at {:.0},{:.0}. Make the window larger with: size",
            at.x, at.y
        )),
    }
}

fn click(copy: &mut Copy, to: &Target, button: PointerButton, times: usize) -> Result<(), String> {
    let (at, named) = place(copy, to)?;
    // Time for the last click to be one of its own.
    while copy
        .let_go
        .is_some_and(|(when, place)| copy.time() - when < TWICE.0 && place.distance(at) < TWICE.1)
    {
        copy.step(1);
    }
    copy.send(Event::PointerMoved(at));
    if let (Some(id), Target::Named(name, _)) = (named, to) {
        reaches(copy, name, id)?;
    }
    for _ in 0..times {
        for pressed in [true, false] {
            copy.send(Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
    }
    copy.let_go = Some((copy.time(), at));
    Ok(())
}

/// A click goes to whatever is on top where the pointer is. Where that
/// isn't the control named, behind a sheet for one, the line would press
/// something else or nothing and look done all the same.
fn reaches(copy: &mut Copy, name: &str, id: u64) -> Result<(), String> {
    // A frame with the pointer there, for the window to say what is under it.
    copy.step(1);
    let under: Vec<u64> = copy.h.ctx.interaction_snapshot(|now| {
        let held = now.contains_pointer.iter();
        held.map(|widget| widget.value()).collect()
    });
    if tree::within(&copy.h, id)
        .iter()
        .any(|part| under.contains(part))
    {
        return Ok(());
    }
    Err(match tree::sheet_over(&copy.h, id) {
        Some(sheet) => format!(
            "{name:?} is behind the sheet {sheet:?}, so a click would not reach it. Close \
             the sheet first."
        ),
        None => format!(
            "Something else is over the middle of {name:?}, so a click there would not \
             reach it. To click what is there, give the point: click <x>,<y>"
        ),
    })
}

/// What a screen reader does to a control, which needs no pointer and no
/// place on the screen.
fn by_reader(
    copy: &mut Copy,
    to: &Target,
    act: impl FnOnce(&egui_kittest::Node<'_>),
) -> Result<(), String> {
    let Target::Named(name, nth) = to else {
        return Err("A screen reader goes by name, not by a point.".into());
    };
    copy.step(1);
    act(&tree::one(&copy.h, name, *nth)?);
    copy.step(1);
    Ok(())
}

/// Text goes to the field the keyboard is on. With none there the window
/// drops it, and a line that typed into nothing would look done.
fn typed(copy: &mut Copy, text: Event) -> Result<(), String> {
    copy.step(1);
    if !tree::takes_text(&copy.h) {
        return Err(
            "No field has the keyboard, so the text would go nowhere. Click or focus one \
             first; \"focused\" says where the keyboard is."
                .into(),
        );
    }
    copy.send(text);
    Ok(())
}

fn press(copy: &mut Copy, held: Modifiers, key: Key) -> Result<(), String> {
    // The window gets no key for these: egui-winit hands on what they mean.
    if held.command && !held.shift && !held.alt {
        let meant = match key {
            Key::C => Some(Event::Copy),
            Key::X => Some(Event::Cut),
            Key::V => {
                return Err(
                    "A driver has no clipboard to paste from. Give the text with: paste".into(),
                );
            }
            _ => None,
        };
        if let Some(event) = meant {
            copy.send(event);
            return Ok(());
        }
    }
    if held.any() {
        copy.send(Event::ModifiersChanged(held));
    }
    for pressed in [true, false] {
        copy.send(Event::Key {
            key,
            pressed,
            modifiers: held,
            repeat: false,
            physical_key: None,
        });
    }
    if held.any() {
        copy.send(Event::ModifiersChanged(Modifiers::NONE));
    }
    Ok(())
}

fn drag(copy: &mut Copy, from: Pos2, to: Pos2) {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    copy.send(Event::PointerMoved(from));
    copy.send(button(from, true));
    // A drag starts once the pointer has moved, and a list follows it
    // frame by frame.
    for part in 1..=6 {
        copy.send(Event::PointerMoved(from.lerp(to, part as f32 / 6.0)));
    }
    copy.send(button(to, false));
    copy.let_go = Some((copy.time(), to));
}

/// Runs the copy in step with the clock on the wall until `name` shows,
/// or is gone, for at most `within` seconds.
fn wait(copy: &mut Copy, name: &str, within: f32, shows: bool) -> Result<(), String> {
    let start = Instant::now();
    loop {
        copy.step(1);
        if tree::find(&copy.h, name).is_empty() != shows {
            return Ok(());
        }
        if start.elapsed().as_secs_f32() >= within {
            return Err(match shows {
                true => format!("{name:?} did not show within {within} seconds."),
                false => format!("{name:?} was still there after {within} seconds."),
            });
        }
        std::thread::sleep(Duration::from_secs_f32(FRAME));
    }
}
