//! Two versions of a note side by side over the scratchpad: which two, what
//! changed from one to the other, and a button that brings the older back.
use super::{Draft, Original, Spot};
use crate::core::{Action, UiState};
use crate::scratchpad::{Change, Entry, Version};
use crate::ui::theme::Palette;
use crate::ui::tips::Tips as _;
use crate::ui::{App, dialogs, file_header, focus, links, rows, sheets, tick_mark, widgets};
use crate::viewer::Shown;
use egui::{Button, Response, Ui};
use std::sync::Arc;
use uuid::Uuid;

mod sides;

/// The two versions that show.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Compare {
    /// Their numbers, the older first.
    pair: [u32; 2],
    /// The newest there was when they were chosen.
    newest: u32,
    shown: Arc<Shown>,
    /// Which opening this is: each starts at the first difference.
    opened: u64,
}

impl Compare {
    /// The newest version of `e` beside the one before it.
    fn newest(e: &Entry) -> Option<Compare> {
        Compare::of(e, [e.earlier.last()?.number, e.now.number])
    }

    /// The versions `pair` of `e`, unless one of them is gone.
    fn of(e: &Entry, pair: [u32; 2]) -> Option<Compare> {
        let [older, newer] = pair.map(|number| e.version(number));
        Some(Compare {
            pair,
            newest: e.now.number,
            shown: Arc::new(Shown::of_texts(&older?.note.text, &newer?.note.text)),
            opened: Uuid::new_v4().as_u64_pair().0,
        })
    }

    /// The two in `e`, or its newest ones if one of them is gone.
    fn within<'a>(&mut self, e: &'a Entry) -> Option<[&'a Version; 2]> {
        let both = |c: &Compare| Some([e.version(c.pair[0])?, e.version(c.pair[1])?]);
        both(self).or_else(|| {
            *self = Compare::newest(e)?;
            both(self)
        })
    }
}

/// What its user asks for in the sheet.
enum Asked {
    /// These two versions instead.
    Pair([u32; 2]),
    BringBack(u32),
    Wrap(bool),
    Close,
}

impl Original {
    /// The note itself, unless it was cleared meanwhile.
    pub(super) fn entry<'a>(&self, s: &'a UiState) -> Option<&'a Entry> {
        s.scratchpad.iter().find(|e| e.id == self.id)
    }
}

impl Draft {
    /// `field` with a link to the versions of the note after it, once there
    /// are several.
    pub(super) fn beside_versions(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        field: impl FnOnce(&mut Ui, &mut Draft) -> Response,
    ) -> Response {
        let entry = self.original.as_ref().and_then(|o| o.entry(s));
        let several = entry.filter(|e| !e.earlier.is_empty());
        let gap = several.map_or(0.0, |_| links::gap(ui));
        let row = rows::Ends::new(ui, "the note's name").spacing(gap);
        let link = |ui: &mut Ui| {
            let text = format!("Versions ({})", several?.earlier.len() + 1);
            let route = Palette::of(ui.ctx()).route;
            Some(focus::keep(ui, "versions", |ui| {
                links::quiet(ui, &text, Some(route))
            }))
        };
        let (field, link) = row.show(ui, |ui| field(ui, self), link);
        if let (Some(r), Some(e)) = (link, several) {
            self.land(Spot::Versions, &r);
            if r.clicked() {
                self.versions = Compare::newest(e);
            }
        }
        field
    }
}

impl App {
    /// The sheet over the scratchpad while two versions of its note show.
    pub(super) fn versions_sheet(&mut self, ui: &Ui, s: &UiState, d: &mut Draft) {
        let entry = d.original.as_ref().and_then(|o| o.entry(s));
        let (Some(mut c), Some(e)) = (d.versions.take(), entry) else {
            return;
        };
        let Some(both) = c.within(e) else {
            return;
        };
        let wrap = !s.me.unwrapped;
        let r = dialogs::sheet(ui, "note versions", dialogs::wide(ui), true, |ui| {
            let title = format!("Versions of {}", e.now.note.name);
            // Beside the title, one that comes moves nothing that is read.
            let new = (e.now.number > c.newest).then_some(e.now.number);
            let link = |ui: &mut Ui| new.is_some_and(|n| sides::new_version(ui, n));
            let (follows, lost) =
                file_header::title_beside(ui, &title, |ui| focus::watch(ui, "a new version", link));
            // What the sheet was opened for comes after them.
            let pair = sheets::starts_past(ui, |ui| sides::pickers(ui, e, both, c.opened, lost));
            // What changed since the one that was read last.
            let pair = pair.or(follows.then_some([c.pair[1], e.now.number]));
            // Each opening starts anew, what is over the lines too.
            ui.push_id(c.opened, |ui| sides::body(ui, &c, both, wrap));
            ui.add_space(12.0);
            pair.map(Asked::Pair).or(foot(ui, d, e, both[0], wrap))
        });
        match r.inner.or(r.dismissed.then_some(Asked::Close)) {
            Some(Asked::Close) => return,
            Some(Asked::Wrap(on)) => self.act(Action::WrapLines(on)),
            Some(Asked::Pair(pair)) => c = Compare::of(e, pair).unwrap_or(c),
            Some(Asked::BringBack(number)) => {
                d.bringing_back = Some(number);
                d.ask(self, Change::BringBack(e.id, number), Spot::Versions);
                return;
            }
            None => {}
        }
        d.versions = Some(c);
    }
}

/// How long lines show, the button that brings `older` back, and Close.
fn foot(ui: &mut Ui, d: &Draft, e: &Entry, older: &Version, wrap: bool) -> Option<Asked> {
    let mut asked = None;
    let mut on = wrap;
    let boxes = |ui: &mut Ui| {
        if tick_mark::checkbox(ui, &mut on, "Wrap lines").changed() {
            asked = Some(Asked::Wrap(on));
        }
    };
    let buttons = |ui: &mut Ui| {
        let back = bring_back(ui, d, e, older);
        let close = widgets::primary(ui, "Close").clicked();
        match (back.clicked(), close) {
            (true, _) => Some(Asked::BringBack(older.number)),
            (_, true) => Some(Asked::Close),
            _ => None,
        }
    };
    let pressed = dialogs::status_row(ui, boxes, buttons);
    pressed.or(asked)
}

/// The button that has the note hold what `older` held.
fn bring_back(ui: &mut Ui, d: &Draft, e: &Entry, older: &Version) -> Response {
    let why = if older.is_empty() {
        Some("Nothing is left of it. Its files made room for newer ones.")
    } else if d.dirty() {
        Some("Save or discard your edits first.")
    } else if e.holds(&older.note, &older.files) {
        Some("The note holds this already.")
    } else {
        None
    };
    let button = Button::new(format!("Restore version {}", older.number));
    let r = ui.add_enabled(why.is_none(), button);
    match why {
        Some(why) => r.off(why),
        None => r,
    }
}
