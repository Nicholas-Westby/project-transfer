//! The menu for a step: a field to find a command in, those of this project
//! under it and, in sight below those, the ways to the others and to what
//! the app does itself.

use super::Choices;
use super::built_in::why_not;
use super::list::{List, others};
use super::row::{Goes, Page, Pick, Row};
use crate::chain::CHAIN_FOLDER;
use crate::plain::caseless;
use crate::secrets::read_as;
use crate::ui::found_rows::{self, Lit, arrows};
use crate::ui::{focus, menu, rows, said, tips, widgets};
use egui::accesskit::{Node, Role};
use egui::{Id, Key, Modifiers, Response, RichText, TextEdit, Ui, WidgetInfo};

/// How high the menu gets, and what is enough to open it under its button:
/// the field, four commands and the way to other projects.
const TALL: f32 = 380.0;
const ENOUGH: f32 = 230.0;
/// How much of a script shows beside the menu.
const LINES: usize = 12;

/// What it means for a script that it is another project's.
fn elsewhere() -> String {
    format!(
        "Commands of other projects run in their own folder, with this project's in {}.",
        read_as(CHAIN_FOLDER)
    )
}

/// What there is to choose from, and what the step does now.
type Of<'a> = (Choices<'a>, Option<Pick>);

/// `menu` with all there is for the step `tag`. Returns what was chosen in
/// it.
pub fn menu(ui: &Ui, menu: menu::Menu, of: Of, tag: &str) -> Option<Pick> {
    let id = menu.id().with("what it shows");
    let kept = ui.data_mut(|d| d.remove_temp::<Option<Look>>(id));
    let mut look = kept.flatten().filter(|_| menu.is_open());
    if let Some(look) = &mut look {
        look.escape(ui, of);
    }
    let mut taken = None;
    let (menu, over, room) = menu.stays().side(ENOUGH);
    let shown = menu.show(|ui| {
        let look = look.get_or_insert_with(|| Look::new(of));
        match look.draw(ui, id, of, tag, (over, room.min(TALL))) {
            Some(Goes::Take(which)) => {
                taken = Some(which);
                ui.close();
            }
            Some(Goes::To(page)) => {
                look.turn(of, page);
                rows::again(ui.ctx(), "a page of the menu turned");
            }
            None => {}
        }
    });
    if shown.is_some() {
        ui.data_mut(|d| d.insert_temp(id, look));
    }
    taken
}

/// What the menu shows while it is open.
#[derive(Clone)]
struct Look {
    page: Page,
    text: String,
    lit: Lit,
    /// A key took the light there: that row then says what it runs, and to
    /// a screen reader it is where the keyboard is.
    by_key: bool,
    /// The field has yet to take the keyboard, and the list to go to the
    /// row that is lit.
    fresh: bool,
    /// How high the page got, and how high what stands round its list is.
    tall: f32,
    fixed: f32,
}

impl Look {
    fn new(of: Of) -> Look {
        let mut look = Look {
            page: Page::Own,
            text: String::new(),
            lit: Lit::default(),
            by_key: false,
            fresh: true,
            tall: 0.0,
            fixed: 0.0,
        };
        look.turn(of, Page::Own);
        look
    }

    /// Shows `page` with the command lit that the step has or, going back,
    /// what led here.
    fn turn(&mut self, (choices, present): Of, page: Page) {
        let from = std::mem::replace(&mut self.page, page);
        (self.by_key, self.fresh, self.tall) = (false, true, 0.0);
        self.text.clear();
        let list = List::new(choices, page, "", present);
        let now = present.and_then(|pick| list.place(Goes::Take(pick)));
        self.lit.at = list.led(from).or(now).unwrap_or(list.first());
    }

    /// Escape first takes back what was typed, then the page. Only then does
    /// it close the menu, as it does every other.
    fn escape(&mut self, ui: &Ui, of: Of) {
        let back = List::new(of.0, self.page, "", None).back;
        let page = match (self.text.is_empty(), back.map(|row| row.goes)) {
            (false, _) => self.page,
            (true, Some(Goes::To(page))) => page,
            _ => return,
        };
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.turn(of, page);
        }
    }

    /// Draws the field and the rows, `room` high at most. Returns what was
    /// chosen in them.
    fn draw(
        &mut self,
        ui: &mut Ui,
        id: Id,
        of: Of,
        tag: &str,
        (over, room): (bool, f32),
    ) -> Option<Goes> {
        let id = id.with("search");
        // One that Tab took to a row has the arrows there as in any menu.
        let typing = ui.memory(|m| m.focused().is_none_or(|has_it| has_it == id));
        let moved = if typing { arrows(ui) } else { 0 };
        let edit = TextEdit::singleline(&mut self.text)
            .id(id)
            .hint_text(match self.page {
                Page::Own if others(of.0.all, of.0.p).next().is_none() => "Search commands",
                Page::Own => "Search all projects",
                Page::Others => "Search other projects",
                Page::Of(_) | Page::BuiltIn => "Search these commands",
            })
            .desired_width(f32::INFINITY);
        let field = widgets::field(ui, edit);
        said::field(ui, &field, &format!("Search commands for {tag}"));
        let mut follow = moved != 0 || field.changed();
        // The frame a menu opens in lays it out unseen.
        if ui.is_visible() && std::mem::take(&mut self.fresh) {
            field.request_focus();
            follow = true;
        }
        let list = List::new(of.0, self.page, &self.text, of.1);
        if field.changed() {
            (self.lit.at, self.by_key) = (list.first(), false);
        }
        self.by_key |= moved != 0;
        let last = list.each().count().saturating_sub(1);
        self.lit.at = self.lit.at.saturating_add_signed(moved).min(last);
        let pointed = self.lit.pointed(ui, follow);

        let mut goes = None;
        let mut n = 0;
        let mut row = |ui: &mut Ui, row: &Row| {
            let lit = n == self.lit.at;
            let r = line(ui, row, lit, of.1);
            if lit && follow {
                r.scroll_to_me(None);
            }
            if lit && self.by_key {
                let at = r.id.accesskit_id();
                let field = |n: &mut Node| n.set_active_descendant(at);
                ui.ctx().accesskit_node_builder(id, field);
            }
            if r.clicked() {
                goes = Some(row.goes);
            } else if pointed && !lit && ui.rect_contains_pointer(r.rect) {
                (self.lit.at, self.by_key) = (n, false);
                ui.ctx().request_repaint();
            }
            let tip = row.script.map(script_of);
            if let Some(tip) = tip.or(row.about.as_ref().map(RichText::new)) {
                tips::item_lit(r, tip, lit && self.by_key);
            }
            n += 1;
        };
        list.back.iter().for_each(|back| row(ui, back));
        let top = ui.min_rect().bottom();
        if !list.rows.is_empty() {
            let least = 3.0 * ui.spacing().interact_size.y;
            let room = (room - self.fixed).max(least);
            // Each page scrolls by itself.
            ui.push_id(self.page, |ui| {
                menu::list(ui, room, |ui| {
                    let mut under = None;
                    for each in &list.rows {
                        let head = each.head.filter(|_| list.headed);
                        if head != under {
                            under = head;
                            ui.add_space(4.0);
                            menu::note(ui, head.map_or("", |(_, name)| name));
                        }
                        row(ui, each);
                    }
                });
            });
        }
        let of_list = ui.min_rect().bottom() - top;
        if !list.end.is_empty() && !list.rows.is_empty() {
            ui.separator();
        }
        list.end.iter().for_each(|end| row(ui, end));
        self.words(ui, &list);
        self.settle(ui, of_list, over);
        if widgets::entered(ui, &field) {
            goes = list.each().nth(self.lit.at).map(|row| row.goes);
        }
        goes
    }

    /// What there is to say of the rows, under them.
    fn words(&self, ui: &mut Ui, list: &List) {
        let text = self.text.trim();
        let words = match (list.rows.is_empty(), list.more) {
            (true, _) if !text.is_empty() => match why_not(&caseless(text)) {
                Some(why) => why.into(),
                None => format!("Nothing matches “{text}”."),
            },
            (_, 0) if list.rows.iter().any(|row| row.of.is_some()) => elsewhere(),
            (_, 0) => return,
            (_, n) => format!("{n} more. Keep typing to narrow them down."),
        };
        ui.add_space(4.0);
        let r = menu::note(ui, &words);
        if !text.is_empty() {
            said::polite(ui, &r);
        }
    }

    /// Learns how high the menu is without its list, which gets the rest of
    /// the room. One that stands over its button keeps the height it had,
    /// or its field would move with every key.
    fn settle(&mut self, ui: &mut Ui, of_list: f32, over: bool) {
        let all = ui.min_rect().height();
        let known = std::mem::replace(&mut self.fixed, all - of_list);
        if (known - self.fixed).abs() > 0.5 {
            if ui.is_visible() {
                rows::again(ui.ctx(), "the room for a list in a menu changed");
            }
            return;
        }
        if over && all < self.tall {
            ui.add_space(self.tall - all);
        }
        self.tall = self.tall.max(all);
    }
}

/// One row, lit where Enter takes it.
fn line(ui: &mut Ui, row: &Row, lit: bool, present: Option<Pick>) -> Response {
    let r = focus::keep(ui, row.goes, |ui| {
        found_rows::row(ui, lit, row.shown(), &row.detail)
    });
    let name = row.said();
    match (row.goes, present) {
        (Goes::Take(pick), Some(present)) => {
            let now = pick == present;
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, now, &name));
            r
        }
        _ => {
            let r = said::named(r, &name);
            // Lit isn't chosen, which is all that a mark of one can say.
            ui.ctx().accesskit_node_builder(r.id, Node::clear_toggled);
            r
        }
    }
}

/// The beginning of a script, which can be longer than the window is high.
fn script_of(line: &str) -> RichText {
    let mut lines = line.lines();
    let mut text = lines.by_ref().take(LINES).collect::<Vec<_>>().join("\n");
    if lines.next().is_some() {
        text.push_str("\n…");
    }
    widgets::mono(text)
}
