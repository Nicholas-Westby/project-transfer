//! An input that takes files, in a run sheet: a button that opens the
//! system's file picker, and the files chosen, each with what shows of it
//! and a button that takes it off the list. What is wrong with them is said
//! under them; the command gets copies, so the files themselves are safe.

use super::file_preview::{self, Card, Known, Opened};
use super::picker::FolderPicker;
use super::theme::Palette;
use super::value_box::caption;
use super::{links, said, tips, widgets};
use crate::command_inputs::Input;
use crate::input_types::Files;
use crate::pictures::still::By;
use crate::run_files::{MAX_BYTES, MAX_FILES, Previews, Problem};
use crate::units;
use egui::{Align, Label, Response, RichText, Ui};
use std::path::{Path, PathBuf};

/// What a sheet chooses files with, and shows them by.
#[derive(Clone, Copy)]
pub(super) struct Chooser<'a> {
    pub picker: &'a dyn FolderPicker,
    pub previews: &'a Previews,
}

/// The files chosen for an input, and which of them show in place.
pub(super) struct Chosen<'a> {
    pub files: &'a mut Vec<PathBuf>,
    pub opened: &'a mut Opened,
}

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
    Chosen {
        files: chosen,
        opened,
    }: Chosen,
    Chooser { picker, previews }: Chooser,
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
    let total = total(chosen, shown.sizes);
    let button = ui.horizontal_wrapped(|ui| {
        let button = ui.button(words);
        if let Some(total) = total {
            widgets::small_muted(ui, total);
        }
        button
    });
    // Two inputs that take files would have two of each otherwise.
    let button = said::named(button.inner, &format!("{words} for {name}"));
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
    let list = Chosen {
        files: chosen,
        opened,
    };
    if let Some(remove) = cards(ui, name, list, previews, shown.sizes) {
        changed = true;
        // The last file takes its button with it.
        if chosen.is_empty() && remove.has_focus() {
            button.request_focus();
        }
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
        let about = Label::new(RichText::new(about(takes)).small().color(pal.muted()));
        ui.add(about.wrap());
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

/// The files chosen for the input called `name`. The button that took one
/// off the list, if one did.
fn cards(
    ui: &mut Ui,
    name: &str,
    chosen: Chosen,
    previews: &Previews,
    sizes: &dyn Fn(&Path) -> Option<u64>,
) -> Option<Response> {
    let removed = Palette::of(ui.ctx()).removed;
    let mut remove = None;
    let mut above: Option<Response> = None;
    let names: Vec<String> = chosen.files.iter().map(|p| name_of(p)).collect();
    let places = places(chosen.files, &names);
    for (i, path) in chosen.files.iter().enumerate() {
        ui.add_space(if i == 0 { 4.0 } else { 6.0 });
        let at = places[i].as_ref().map(|p| format!("in {p}"));
        let card = Card {
            name: &names[i],
            of: name,
            size: sizes(path),
            place: at.as_deref(),
            path: Some(path),
            known: Known::of(ui, previews, (path, By::User), i, chosen.opened),
        };
        let r = file_preview::card_with(ui, i, &card, chosen.opened, |ui| {
            let r = links::quiet(ui, "Remove", Some(removed));
            let named = format!("Remove {} from {name}", card.which());
            // Where the file is, for a keyboard and a screen reader too.
            tips::tip(said::named(r, &named), path.display().to_string())
        });
        if r.clicked() {
            remove = Some((i, r.clone(), above.take()));
        }
        above = Some(r);
    }
    let (i, button, above) = remove?;
    chosen.files.remove(i);
    chosen.opened.removed(i);
    // The button of the next file takes its place, if there is one.
    if i == chosen.files.len()
        && button.has_focus()
        && let Some(above) = above
    {
        above.request_focus();
    }
    Some(button)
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

/// "3 files, 2.4 MB", without their size until each one's is known. It goes
/// beside the button over them, as many of them show a good way down.
/// Nothing for a single one: its card says as much.
fn total(chosen: &[PathBuf], sizes: &dyn Fn(&Path) -> Option<u64>) -> Option<String> {
    if chosen.len() < 2 {
        return None;
    }
    let files = widgets::plural(chosen.len() as u64, "file", "files");
    let bytes: Option<u64> = chosen.iter().map(|p| sizes(p)).sum();
    Some(match bytes {
        Some(bytes) => format!("{files}, {}", units::size(bytes)),
        None => files,
    })
}

/// What the input takes, and what becomes of that.
fn about(takes: Files) -> String {
    let most = units::size(MAX_BYTES);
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
        "{number}, up to {MAX_FILES} and {most} in all. The command gets a folder with copies \
         of them, removed when the command ends."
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
