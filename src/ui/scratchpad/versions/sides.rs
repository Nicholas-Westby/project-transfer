//! The two sides of the sheet: which version each is, with the list to choose
//! another from, what is in it besides its text, and the texts.
use super::Compare;
use crate::plain::name as plain_name;
use crate::scratchpad::{Author, Entry, Version};
use crate::transfer::projects::now_ms;
use crate::ui::file_layout::Lines;
use crate::ui::file_line::ROW;
use crate::ui::file_pair::Two;
use crate::ui::theme::Palette;
use crate::ui::widgets::{self, ago};
use crate::ui::{dialogs, file_both, file_diffs, file_notes, links, marks, menu, said, sheet_room};
use crate::units;
use crate::viewer::Alike;
use egui::{Align, Label, Layout, RichText, Ui, vec2};

/// The least room the versions keep in a window too short for more: three
/// lines and the buttons over them.
const LEAST: f32 = 3.0 * ROW + 36.0;
/// How wide the list of versions is at least: under a narrow button too, each
/// is told on one line or two.
const WIDE: f32 = 380.0;

/// "Version 3 (newest) · from Laptop · 4 min ago". Only what another computer
/// wrote starts with "from", whatever that computer is called.
fn told(v: &Version, e: &Entry) -> String {
    let newest = if v.number == e.now.number {
        " (newest)"
    } else {
        ""
    };
    let again = v.again.map(|n| format!(", version {n} again"));
    let by = match &v.by {
        Author::User => "written here".to_owned(),
        Author::Program => "by a program here".to_owned(),
        Author::Computer { name, .. } => format!("from {name}"),
    };
    let (n, again) = (v.number, again.unwrap_or_default());
    format!(
        "Version {n}{again}{newest} · {by} · {}",
        ago(now_ms(), v.at_ms)
    )
}

/// Two columns, each over the text of its version.
fn over_both<R>(ui: &mut Ui, opened: u64, add: impl FnOnce(&mut [Ui]) -> R) -> R {
    let beside = file_both::beside(ui, opened);
    ui.scope(|ui| {
        ui.set_max_width(ui.available_width() - beside);
        ui.columns(2, add)
    })
    .inner
}

/// A link to version `number`, which came after the ones that show were
/// chosen. Returns whether it was followed.
pub(super) fn new_version(ui: &mut Ui, number: u32) -> bool {
    let route = Palette::of(ui.ctx()).route;
    let r = links::quiet(ui, &format!("Show new version {number}"), Some(route));
    said::polite(ui, &r);
    r.clicked()
}

/// Which version is on either side and the lists that choose others. The
/// older one is always on the left, and the list of the newer ones `takes`
/// the keyboard. Returns the pair to show instead.
pub(super) fn pickers(
    ui: &mut Ui,
    e: &Entry,
    both: [&Version; 2],
    opened: u64,
    takes: bool,
) -> Option<[u32; 2]> {
    let [older, newer] = both.map(|v| v.number);
    let all: Vec<&Version> = e.versions().collect();
    let place = |number| all.iter().position(|v| v.number == number).unwrap_or(0);
    over_both(ui, opened, |cols| {
        let before = &all[..place(newer)];
        let left = picker(&mut cols[0], e, both[0], before, "older", false);
        let right = picker(&mut cols[1], e, both[1], &all[1..], "newer", takes);
        match (left, right) {
            (Some(v), _) => Some([v, newer]),
            // Beside the same one as before, or if that isn't older, the
            // one before it.
            (_, Some(v)) if older < v => Some([older, v]),
            (_, Some(v)) => Some([all[place(v) - 1].number, v]),
            _ => None,
        }
    })
}

/// The version `v` over its text, in a list of `all` that can stand there,
/// which `takes` the keyboard. Returns the one chosen instead.
fn picker(
    ui: &mut Ui,
    e: &Entry,
    v: &Version,
    all: &[&Version],
    which: &str,
    takes: bool,
) -> Option<u32> {
    let text = told(v, e);
    if all.len() < 2 {
        // As tall as a list, which it is once another version comes.
        let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
        let label = Label::new(RichText::new(&text).strong()).truncate();
        let row = Layout::left_to_right(Align::Center);
        ui.allocate_ui_with_layout(size, row, |ui| ui.add(label));
        return None;
    }
    let r = widgets::dropdown(ui, RichText::new(&text), true);
    let r = said::named(r, &format!("{text}. Choose the {which} version"));
    if takes {
        r.request_focus();
    }
    let mut chosen = None;
    let (tall, wide) = (menu::room(ui, &r).y, r.rect.width().max(WIDE));
    menu::under(&r, &format!("The {which} version"))
        .width(wide)
        .show(|ui| {
            menu::list(ui, tall, |ui| {
                for one in all.iter().rev() {
                    if marks::choice(ui, one.number == v.number, told(one, e)).clicked() {
                        chosen = Some(one.number);
                        ui.close();
                    }
                }
            });
        });
    chosen.filter(|n| *n != v.number)
}

/// What the names and files of the versions say, and their texts.
pub(super) fn body(ui: &mut Ui, c: &Compare, both: [&Version; 2], wrap: bool) {
    let [older, newer] = both;
    let said = [besides(older, newer), besides(newer, older)];
    let shown = &c.shown;
    let whose = both.map(|v| format!("in version {}", v.number));
    let sentence = match (shown.differences.is_empty(), shown.alike) {
        // All else that lines don't show, no note has.
        (true, Some(Alike::Lines(_))) => {
            "The lines are the same in both. Only the line break at the end differs.".to_owned()
        }
        (true, _) => "The text is the same in both.".to_owned(),
        (false, _) => file_diffs::summary(shown, &whose[1], wrap),
    };
    let beside = file_diffs::fits(ui, &sentence, shown.differences.len());
    let beside = beside && !shown.differences.is_empty();
    let about = |ui: &mut Ui| {
        if said.iter().any(|s| !s.is_empty()) {
            over_both(ui, c.opened, |cols| {
                for (ui, said) in cols.iter_mut().zip(&said) {
                    // Columns stretch the words of a line to its ends.
                    let left = Layout::top_down(Align::LEFT);
                    ui.with_layout(left, |ui| widgets::small_muted(ui, said));
                }
            });
        }
        if !beside {
            widgets::muted(ui, &sentence);
        }
    };
    let texts = [&shown.here, &shown.there].map(|p| p.as_ref().and_then(file_notes::text_of));
    let [Some(a), Some(b)] = texts else {
        return;
    };
    if a.is_empty() && b.is_empty() {
        return dialogs::sheet_body(ui, |ui| about(ui));
    }
    let names = both.map(|v| format!("Version {}", v.number));
    let two = Two {
        lines: Lines {
            texts: [a, b],
            rows: &shown.rows,
            within: &shown.within,
            differences: &shown.differences,
        },
        names: [&names[0], &names[1]],
        whose: [&whose[0], &whose[1]],
        in_order: true,
        opened: c.opened,
        wrap,
    };
    let sentence = beside.then_some(sentence.as_str());
    sheet_room::split(
        ui,
        "About these versions",
        (LEAST, 0.0),
        about,
        |ui, tall| file_both::show(ui, &two, sentence, tall),
    );
}

/// What `v` has besides its text that `other` doesn't have, in words.
fn besides(v: &Version, other: &Version) -> String {
    let mut said = Vec::new();
    if v.note.name != other.note.name {
        said.push(format!("Named “{}”.", v.note.name));
    }
    if v.files != other.files {
        // Sizes tell two of one name apart.
        let bytes: Option<u64> = v.files.iter().map(|f| f.bytes).sum();
        let size = bytes.map_or(String::new(), |n| format!(" ({})", units::size(n)));
        match &v.files[..] {
            [] if v.files_gone => {}
            [] => said.push("No files.".into()),
            [one] => said.push(format!("With {}{size}.", plain_name(&one.name))),
            [first, rest @ ..] => {
                let (first, n) = (plain_name(&first.name), rest.len());
                said.push(format!("With {first} and {n} more{size}."));
            }
        }
    }
    if v.files_gone {
        said.push("Files that came with it made room for newer ones.".into());
    }
    said.join(" ")
}
