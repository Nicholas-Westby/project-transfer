use super::{App, scroll, widgets};
use crate::core::{Action, UiState};
use crate::ignore_rules::suggest::{best, normalized, usable};
use crate::transfer::FolderPreview;
use egui::{Button, ScrollArea, Ui};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Suggestions {
    /// The folder asked about, and what was asked of it since the answer
    /// that shows: each text with the ID its answer comes under.
    root: PathBuf,
    asked: Vec<(Uuid, String)>,
    /// The last answer to one of them.
    answer: Option<(Uuid, std::sync::Arc<[String]>)>,
    current: Option<(Uuid, String, usize)>,
    matches: Vec<String>,
}

impl Suggestions {
    pub fn local(
        &mut self,
        app: &App,
        ui: &mut Ui,
        s: &UiState,
        root: &Path,
        input: &mut String,
    ) -> bool {
        let query = normalized(input);
        if self.root != root {
            *self = Self {
                root: root.to_owned(),
                ..Default::default()
            };
        }
        // The folder is read for the text as it is now: a sample taken
        // before a name was typed holds only the first names of a large
        // folder.
        if self.asked.last().is_none_or(|(_, text)| *text != query) {
            let id = Uuid::new_v4();
            app.act(Action::SuggestPaths(id, root.to_owned(), query.clone()));
            self.asked.push((id, query.clone()));
        }
        // Until that answer comes, the one before it shows, narrowed to
        // the text here, so the list doesn't go and come back at each key.
        if let Some((key, paths)) = &s.suggestions
            && let Some(at) = self.asked.iter().position(|(id, _)| id == key)
        {
            self.asked.drain(..at);
            self.answer = Some((*key, paths.clone()));
        }
        let Some((id, paths)) = &self.answer else {
            return false;
        };
        let key = (*id, query, paths.len());
        if self.current.as_ref() != Some(&key) {
            self.matches = best(input, paths.iter().map(String::as_str));
            self.current = Some(key);
        }
        self.show(ui, input)
    }

    pub fn preview(&mut self, ui: &mut Ui, folder: &FolderPreview, input: &mut String) -> bool {
        let key = (folder.folder, input.clone(), folder.ignored.dirs.len());
        if self.current.as_ref() != Some(&key) {
            let ignored = folder
                .ignored
                .dirs
                .iter()
                .take(4096)
                .filter(|d| usable(d))
                .map(|d| format!("{d}/"));
            let changes = folder
                .plan
                .changes
                .iter()
                .take(4096)
                .filter(|c| usable(c.rel()))
                .map(|c| format!("{}{}", c.rel(), if c.is_dir() { "/" } else { "" }));
            let extra: Vec<_> = ignored.chain(changes).collect();
            self.matches = best(
                input,
                extra
                    .iter()
                    .chain(&folder.ignored.evidence.paths)
                    .map(String::as_str),
            );
            self.current = Some(key);
        }
        self.show(ui, input)
    }

    fn show(&self, ui: &mut Ui, input: &mut String) -> bool {
        if self.matches.is_empty() {
            return false;
        }
        widgets::small_muted(ui, "Suggested paths");
        scroll::show(
            ui,
            ScrollArea::vertical()
                .id_salt("suggested paths")
                .max_height(130.)
                .auto_shrink([false, true]),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    for path in &self.matches {
                        if ui.add(Button::new(widgets::mono(path)).wrap()).clicked() {
                            input.clone_from(path);
                            return true;
                        }
                    }
                    false
                })
                .inner
            },
        )
        .inner
    }
}
