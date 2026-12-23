//! An input that takes files, in a run sheet: a button that opens the
//! system's file picker, and the files chosen, each with its size and a
//! button that takes it off the list. What is wrong with them is said
//! under them; the command gets copies, so the files themselves are safe.

use super::picker::FolderPicker;
use super::theme::Palette;
use super::value_box::caption;
use super::{links, rows, said, tips, widgets};
use crate::command_inputs::Input;
use crate::input_types::Files;
use crate::run_files::{MAX_BYTES, MAX_FILES, Problem};
use crate::units;
use egui::{Align, Label, Response, RichText, Ui};
use std::path::{Path, PathBuf};

/// What a box shows besides the files this frame.
pub(super) struct Shown<'a> {
    /// What it goes by, which starts with the caption over it.
    pub name: &'a str,
    pub focus: bool,
    /// Run was clicked, so an input without the file it needs says so.
    pub tried: bool,
    pub jump: &'a mut bool,
    /// What is wrong with the files chosen for it.
    pub problems: Vec<&'a Problem>,
    /// The size of each file chosen, where the disk says it.
    pub sizes: &'a dyn Fn(&Path) -> Option<u64>,
}

/// The files chosen for `input`, which takes `takes`, and the button that
/// chooses more. True on a choice or removal, even of a file filled in.
pub(super) fn files_box(
    ui: &mut Ui,
    input: &Input,
    takes: Files,
    chosen: &mut Vec<PathBuf>,
    picker: &dyn FolderPicker,
    shown: Shown,
) -> bool {
    let pal = Palette::of(ui.ctx());
    ui.add_space(8.0);
    caption(ui, &input.label, takes != Files::Any);
    let name = shown.name;
    let (words, title) = match (takes, chosen.is_empty()) {
        (Files::One, true) => ("Choose a file…", format!("Choose a file for {name}")),
        (Files::One, false) => ("Choose another file…", format!("Choose a file for {name}")),
        (Files::AtLeastOne | Files::Any, _) => ("Add files…", format!("Choose files for {name}")),
    };
    let button = ui.button(words);
    // Two inputs that take files would have two of each otherwise.
    let button = said::named(button, &format!("{words} for {name}"));
    if takes != Files::Any {
        // A button can't be a required field, so it says so in words.
        ui.ctx()
            .accesskit_node_builder(button.id, |n| n.set_description("Required"));
    }
    if shown.focus {
        button.request_focus();
    }
    let mut changed = false;
    if button.clicked() {
        let picked = picker.pick_files(&title, takes != Files::One);
        changed = !picked.is_empty();
        match takes {
            Files::One if !picked.is_empty() => *chosen = picked.into_iter().take(1).collect(),
            Files::One => {}
            Files::AtLeastOne | Files::Any => {
                for p in picked {
                    if !chosen.contains(&p) {
                        chosen.push(p);
                    }
                }
            }
        }
    }
    let mut remove = None;
    let names: Vec<String> = chosen.iter().map(|p| name_of(p)).collect();
    let places = places(chosen, &names);
    for (i, path) in chosen.iter().enumerate() {
        let file = &names[i];
        let size = (shown.sizes)(path).map(units::size);
        let at = places[i].as_ref().map(|p| format!("in {p}"));
        let text = [Some(file.clone()), size, at.clone()];
        let text = text.into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let row = rows::Ends::new(ui, (name, "file", i)).wrap();
        let (_, clicked) = row.show(
            ui,
            |ui| {
                let r = ui.label(RichText::new(text).color(pal.ink));
                tips::tip(r, path.display().to_string());
            },
            |ui| {
                let r = links::quiet(ui, "Remove", Some(pal.removed));
                let which = at.map_or_else(|| file.clone(), |at| format!("{file} {at}"));
                let named = format!("Remove {which} from {name}");
                // Where the file is, for a keyboard and a screen reader too.
                let r = tips::tip(said::named(r, &named), path.display().to_string());
                r.clicked()
            },
        );
        if clicked {
            remove = Some(i);
        }
    }
    if let Some(i) = remove {
        chosen.remove(i);
        changed = true;
    }
    let lacking = match takes {
        Files::One => Some("Choose a file."),
        Files::AtLeastOne => Some("Add at least one file."),
        Files::Any => None,
    };
    let wrong: Vec<String> = match lacking.filter(|_| chosen.is_empty()) {
        // Nothing else can be wrong yet, and that isn't before Run.
        Some(why) => shown.tried.then(|| why.to_string()).into_iter().collect(),
        None => shown.problems.iter().map(|p| p.text.clone()).collect(),
    };
    if wrong.is_empty() {
        let about = about(takes, chosen.len(), &chosen_bytes(chosen, shown.sizes));
        ui.add(Label::new(RichText::new(about).small().color(pal.muted())).wrap());
        return changed;
    }
    for why in wrong {
        let said = ui.add(Label::new(RichText::new(why).small().color(pal.removed)).wrap());
        said::error_of(ui, &button, &said);
        if std::mem::take(shown.jump) {
            said.scroll_to_me(Some(Align::Center));
            button.request_focus();
        }
    }
    changed
}

/// Where each file is, for those whose names clash, which is what renaming
/// one of them takes: its folder's name, or the folder's whole path where
/// that clashes too. It tells their rows and buttons apart.
fn places(chosen: &[PathBuf], names: &[String]) -> Vec<Option<String>> {
    let keys: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
    let folders: Vec<String> = chosen
        .iter()
        .map(|p| p.parent().map(name_of).unwrap_or_default())
        .collect();
    let place = |i: usize| {
        let mut twins = (0..chosen.len()).filter(|&j| j != i && keys[j] == keys[i]);
        let first = twins.next()?;
        let folder_too = std::iter::once(first)
            .chain(twins)
            .any(|j| folders[j] == folders[i]);
        let whole = || chosen[i].parent().map(|p| p.display().to_string());
        if folder_too {
            whole()
        } else {
            Some(folders[i].clone())
        }
    };
    (0..chosen.len()).map(place).collect()
}

/// The last part of `path`, or all of it when it has none.
fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// What the files come to, once each one's size is known.
fn chosen_bytes(chosen: &[PathBuf], sizes: &dyn Fn(&Path) -> Option<u64>) -> Option<u64> {
    chosen.iter().map(|p| sizes(p)).sum()
}

/// What the input takes, and what is chosen for it.
fn about(takes: Files, count: usize, bytes: &Option<u64>) -> String {
    let most = units::size(MAX_BYTES);
    let files = widgets::plural(count as u64, "file", "files");
    let so_far = match (count, bytes) {
        (0, _) => String::new(),
        (_, Some(b)) => format!("{files}, {}. ", units::size(*b)),
        (_, None) => format!("{files}. "),
    };
    let number = match takes {
        Files::One => {
            return format!(
                "One file, up to {most}. The command gets a copy of it, removed when the \
                 command ends."
            );
        }
        Files::AtLeastOne => "At least one file",
        Files::Any => "Any number of files",
    };
    format!(
        "{so_far}{number}, up to {MAX_FILES} and {most} in all. The command gets a folder with \
         copies of them, removed when the command ends."
    )
}

/// Run-wide problems, such as too many files in all, under the boxes.
pub(super) fn whole(ui: &mut Ui, problems: &[&Problem]) -> Option<Response> {
    let pal = Palette::of(ui.ctx());
    let mut first = None;
    for p in problems {
        ui.add_space(6.0);
        let r = ui.add(Label::new(RichText::new(&p.text).small().color(pal.removed)).wrap());
        said::error(ui, &r);
        first.get_or_insert(r);
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_of_one_name_are_told_apart_by_where_they_are() {
        let chosen = [
            "/a/shots/login.png",
            "/b/shots/Login.png",
            "/c/old/login.png",
            "/a/home.png",
        ]
        .map(PathBuf::from);
        let names: Vec<String> = chosen.iter().map(|p| name_of(p)).collect();
        let at = |p: &str| Some(p.to_string());
        assert_eq!(
            places(&chosen, &names),
            [at("/a/shots"), at("/b/shots"), at("old"), None]
        );
    }
}
