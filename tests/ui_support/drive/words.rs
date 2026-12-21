//! The lines a driver reads: one command each, with the copy it is for
//! first unless it is for the driver itself.

use egui::{Key, Modifiers, Pos2, pos2};
use std::path::PathBuf;

/// As long as `until` and `gone` wait unless the line says.
const PATIENCE: f32 = 10.0;

/// What a line asks.
#[derive(Debug, PartialEq)]
pub enum Line {
    Start(String),
    Stop(String),
    /// Every copy goes on for so many seconds, as its window would.
    Wait(f32),
    Quit,
    To(String, Ask),
}

/// What a line asks of one copy.
#[derive(Debug, PartialEq)]
pub enum Ask {
    Tree(Option<String>),
    Value(Target),
    Click(Target),
    Double(Target),
    Right(Target),
    Hover(Target),
    /// Pressed as a screen reader presses it, with no pointer.
    Press(Target),
    Focus(Target),
    /// What the keyboard is on.
    Focused,
    Type(String),
    Paste(String),
    Key(Modifiers, Key),
    Scroll(f32, f32),
    Drag(Pos2, Pos2),
    Size(f32, f32),
    Scale(f32),
    Shot(String),
    /// What the next folder or file picker answers; none cancels it.
    Pick(Vec<PathBuf>),
    Step(usize),
    Until(String, f32),
    Gone(String, f32),
}

/// What a pointer or a question goes to.
#[derive(Debug, PartialEq)]
pub enum Target {
    At(Pos2),
    /// The control so named, or the `nth` of them, counted from 1.
    Named(String, Option<usize>),
}

pub fn read(line: &str) -> Result<Line, String> {
    let (first, rest) = split(line);
    match first {
        "quit" if rest.is_empty() => Ok(Line::Quit),
        "start" => copy(rest).map(Line::Start),
        "stop" => copy(rest).map(Line::Stop),
        "wait" => seconds(rest).map(Line::Wait),
        _ => {
            let name = copy(first)?;
            let (verb, rest) = split(rest);
            Ok(Line::To(name, ask(verb, rest)?))
        }
    }
}

/// The first word and what follows its one space, kept as written: text
/// to type may start or end with spaces.
fn split(line: &str) -> (&str, &str) {
    line.split_once(' ').unwrap_or((line, ""))
}

fn copy(name: &str) -> Result<String, String> {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    let taken = ["start", "stop", "wait", "quit"].contains(&name);
    match !name.is_empty() && name.len() <= 16 && name.chars().all(plain) && !taken {
        true => Ok(name.to_owned()),
        false => Err(format!(
            "\"{name}\" is no name for a copy. Use up to 16 lower-case letters, digits or hyphens, \
             such as a or desk-2."
        )),
    }
}

fn ask(verb: &str, rest: &str) -> Result<Ask, String> {
    Ok(match verb {
        "tree" => Ask::Tree((!rest.is_empty()).then(|| rest.to_owned())),
        "value" => Ask::Value(target(rest)?),
        "click" => Ask::Click(target(rest)?),
        "double" => Ask::Double(target(rest)?),
        "right" => Ask::Right(target(rest)?),
        "hover" => Ask::Hover(target(rest)?),
        "press" => Ask::Press(target(rest)?),
        "focus" => Ask::Focus(target(rest)?),
        "focused" if rest.is_empty() => Ask::Focused,
        "type" => Ask::Type(text(rest)?),
        "paste" => Ask::Paste(text(rest)?),
        "key" => {
            let (modifiers, key) = chord(rest)?;
            Ask::Key(modifiers, key)
        }
        "scroll" => match numbers(rest)?[..] {
            [x, y] => Ask::Scroll(x, y),
            _ => return Err("scroll takes two numbers: points right and points down.".into()),
        },
        "drag" => match numbers(rest)?[..] {
            [x, y, to_x, to_y] => Ask::Drag(pos2(x, y), pos2(to_x, to_y)),
            _ => return Err("drag takes four numbers: from x y, to x y.".into()),
        },
        "size" => match numbers(rest)?[..] {
            [w, h] if w >= 200.0 && h >= 200.0 => Ask::Size(w, h),
            _ => return Err("size takes a width and a height of at least 200 points.".into()),
        },
        "scale" => match numbers(rest)?[..] {
            [s] if (0.5..=4.0).contains(&s) => Ask::Scale(s),
            _ => return Err("scale takes one number from 0.5 to 4.".into()),
        },
        "shot" => {
            let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
            match !rest.is_empty() && rest.chars().all(plain) {
                true => Ask::Shot(rest.to_owned()),
                false => {
                    return Err(
                        "shot takes a file name of letters, digits, dots, hyphens and underscores."
                            .into(),
                    );
                }
            }
        }
        "pick" if rest == "nothing" => Ask::Pick(Vec::new()),
        "pick" if !rest.is_empty() => {
            let paths: Vec<&str> = rest.split(" | ").collect();
            // A path is taken as it is, where text reads `\\` as one
            // backslash: two of them, but for the pair a share's name
            // starts with, are a habit from the other lines.
            let doubled = |p: &&str| p.get(1..).is_some_and(|rest| rest.contains("\\\\"));
            if paths.iter().any(doubled) {
                return Err("pick takes a path as it is: write each backslash once.".into());
            }
            Ask::Pick(paths.into_iter().map(PathBuf::from).collect())
        }
        "step" if rest.is_empty() => Ask::Step(1),
        "step" => match rest.parse() {
            Ok(n @ 1..=1000) => Ask::Step(n),
            _ => return Err("step takes a count from 1 to 1000.".into()),
        },
        "until" | "gone" => {
            let (name, within) = match rest.rsplit_once(" within ") {
                Some((name, s)) if s.parse::<f32>().is_ok() => (name, seconds(s)?),
                _ => (rest, PATIENCE),
            };
            if name.is_empty() {
                return Err(format!("{verb} takes the name to wait for."));
            }
            match verb {
                "until" => Ask::Until(text(name)?, within),
                _ => Ask::Gone(text(name)?, within),
            }
        }
        _ => {
            return Err(format!(
                "\"{verb}\" is no command. DEVELOPMENT.md lists them."
            ));
        }
    })
}

fn seconds(text: &str) -> Result<f32, String> {
    match text.parse::<f32>() {
        Ok(s) if (0.0..=600.0).contains(&s) => Ok(s),
        _ => Err("Give a time in seconds, from 0 to 600.".into()),
    }
}

fn numbers(text: &str) -> Result<Vec<f32>, String> {
    let number = |word: &str| match word.parse::<f32>() {
        Ok(n) if n.is_finite() => Ok(n),
        _ => Err(format!("\"{word}\" is not a number.")),
    };
    text.split_whitespace().map(number).collect()
}

fn target(rest: &str) -> Result<Target, String> {
    if let Some(point) = rest.strip_prefix("at ") {
        return match numbers(point)?[..] {
            [x, y] => Ok(Target::At(pos2(x, y))),
            _ => Err("at takes two numbers: x and y, in points from the top left.".into()),
        };
    }
    let (nth, name) = match rest.strip_prefix('#').map(split) {
        Some((n, name)) => match n.parse() {
            Ok(n @ 1..) => (Some(n), name),
            _ => return Err("After # comes which one, counted from 1, then the name.".into()),
        },
        None => (None, rest),
    };
    match name.is_empty() {
        true => Err("Name the control, or give a point with at x y.".into()),
        false => Ok(Target::Named(text(name)?, nth)),
    }
}

/// `written` with its escapes read: `\n`, `\r`, `\t`, `\\` and `\u{200b}`,
/// for what a line of a file can't hold as it is.
pub fn text(written: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut chars = written.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some('u') => {
                let code: String = chars.by_ref().take_while(|c| *c != '}').collect();
                let hex = code.strip_prefix('{').unwrap_or("");
                let read = u32::from_str_radix(hex, 16).ok().and_then(char::from_u32);
                out.push(read.ok_or_else(|| format!("\\u{code}}} is no character."))?);
            }
            other => {
                let shown = other.map(String::from).unwrap_or_default();
                return Err(format!(
                    "\\{shown} is no escape. Write \\\\ for a backslash; \\n, \\r, \\t and \
                     \\u{{200b}} are the others."
                ));
            }
        }
    }
    Ok(out)
}

/// `Ctrl+Shift+Tab`: the keys held, then the key pressed.
fn chord(written: &str) -> Result<(Modifiers, Key), String> {
    let mut parts: Vec<&str> = written.split('+').collect();
    let named = parts.pop().unwrap_or("");
    let key = Key::from_name(named).ok_or_else(|| {
        format!(
            "\"{named}\" is no key. Use egui's names, such as Enter, Tab, Escape, ArrowDown or A."
        )
    })?;
    let mut held = Modifiers::NONE;
    for part in parts {
        // The window gets them as egui-winit hands them on: the command
        // key is ⌘ on a Mac and Ctrl elsewhere, so `Cmd+A` selects all on
        // every system.
        let mac = cfg!(target_os = "macos");
        held |= match part {
            "Shift" => Modifiers::SHIFT,
            "Alt" => Modifiers::ALT,
            "Ctrl" if mac => Modifiers::CTRL,
            "Cmd" if mac => Modifiers::MAC_CMD | Modifiers::COMMAND,
            "Ctrl" | "Cmd" => Modifiers::CTRL | Modifiers::COMMAND,
            _ => {
                return Err(format!(
                    "\"{part}\" is no key to hold. Use Ctrl, Shift, Alt or Cmd."
                ));
            }
        };
    }
    Ok((held, key))
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
