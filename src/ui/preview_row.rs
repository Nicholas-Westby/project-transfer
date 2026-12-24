//! One line of a preview's list: a box that ticks or unticks it, its
//! path, which opens its file with a click, and "Ignore…" at its end
//! while the pointer or the keyboard is on it.

use super::preview::Tick;
use super::preview_keys::{At, Press, hold_arrows};
use super::said;
use super::theme::{self, Palette};
use super::tips::Tips as _;
use super::{focus, focus::Ring, tick_mark};
use egui::style::ScrollAnimation;
use egui::text::LayoutJob;
use egui::{
    Align2, Color32, CursorIcon, FontId, Id, Label, Rect, Role, Sense, StrokeKind, Ui, WidgetInfo,
    pos2, vec2,
};

/// Room kept at the end of every row that can be ignored, so its text
/// never reflows when the button shows.
const IGNORE_ROOM: f32 = 64.0;

/// Room a line's box takes at its start, and the box's side.
const BOX_ROOM: f32 = 20.0;
const BOX: f32 = 12.0;

/// The size of a line's text.
pub(super) const TEXT: f32 = 13.0;

/// Which part of a line was picked.
pub(super) enum Click {
    Open,
    Ignore,
    /// Its box: true to tick it, false to untick it.
    Tick(bool),
}

/// What a line shows, does and is called.
pub(super) struct Row<'a> {
    pub job: LayoutJob,
    /// What it reads, its path, and where that is when the sheet has more
    /// than one folder or project: screen readers tell lines apart by them.
    pub text: &'a str,
    pub rel: &'a str,
    pub place: &'a str,
    /// Its box and its list's color; None for a line whose text starts
    /// with a marker instead.
    pub tick: Option<(Tick, Color32)>,
    pub ignorable: bool,
    pub openable: bool,
}

impl Row<'_> {
    /// Whether anything on the line can be picked.
    pub fn acts(&self) -> bool {
        self.tick.is_some() || self.ignorable || self.openable
    }

    /// The part of the line that says what it is: what a screen reader
    /// hears when the keyboard comes to the line.
    pub fn main(&self, id: Id) -> Id {
        match (self.tick.is_some(), self.openable) {
            (true, _) => id.with("tick"),
            (false, true) => id.with("open"),
            (false, false) => id,
        }
    }

    /// What its box is called: what the line beside it reads.
    fn box_name(&self) -> String {
        match self.place {
            "" => self.text.to_string(),
            place => format!("{}, in {place}", self.text),
        }
    }

    /// "Open" or "Ignore" with its path, and where that is.
    fn named(&self, verb: &str, end: &str) -> String {
        match self.place {
            "" => format!("{verb} {}{end}", self.rel),
            place => format!("{verb} {} in {place}{end}", self.rel),
        }
    }

    /// What Space does to its box: true to tick it, false to untick it.
    /// A box under an unticked folder stays as it is.
    fn flipped(&self) -> Option<bool> {
        let (tick, _) = self.tick.filter(|(tick, _)| *tick != Tick::Under)?;
        Some(tick != Tick::On)
    }
}

/// One line. A box at its start ticks or unticks it. An openable one opens
/// with a click anywhere else on it. An ignorable one shows "Ignore…" at
/// its end while the pointer or the keyboard is on the row, drawn by hand
/// in room kept for it, so showing it never moves the text or the rows
/// below. `at` is what the keyboard makes of the line.
pub(super) fn row(ui: &mut Ui, mut r: Row<'_>, id: Id, at: At) -> Option<Click> {
    let job = std::mem::take(&mut r.job);
    if !r.acts() {
        // The dot before a path is drawn as text; the line is its path.
        said::label(&ui.label(job), r.text);
        return None;
    }
    let width = ui.available_width();
    let (left, top) = (ui.cursor().min.x, ui.cursor().min.y);
    let backdrop = ui.painter().add(egui::Shape::Noop);
    let room = if r.tick.is_some() { BOX_ROOM } else { 0.0 };
    // Made before the text beside it, as a screen reader should meet it.
    let boxed = r.tick.and_then(|(tick, color)| {
        tick_box(ui, pos2(left, top), id.with("tick"), tick, color, || {
            r.box_name()
        })
    });
    let text = ui
        .allocate_ui(vec2((width - IGNORE_ROOM).max(0.0), 0.0), |ui| {
            if room == 0.0 {
                let line = ui.label(job);
                said::label(&line, r.text);
                return line;
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(room);
                ui.add(Label::new(job).wrap())
            })
            .inner
        })
        .inner
        .rect;
    let rect = Rect::from_min_max(pos2(left, text.top()), pos2(left + width, text.bottom()));
    // Added before the Ignore button, which then wins where they overlap.
    // It takes no keyboard: Enter opens the line the keyboard is on.
    let open = r.openable.then(|| {
        let past_box = Rect::from_min_max(pos2(left + room, rect.top()), rect.max);
        let open = ui
            .interact(past_box, id.with("open"), Sense::CLICK)
            .on_hover_cursor(CursorIcon::PointingHand);
        open.widget_info(|| WidgetInfo::labeled(Role::Button, true, r.named("Open", "")));
        open
    });
    let around = rect.expand2(vec2(4.0, 1.0));
    for part in ["open", "tick"] {
        focus::note(ui, id.with(part), around);
    }
    let radius = theme::form(ui.ctx()).radius;
    let pointed = ui.rect_contains_pointer(rect);
    if pointed {
        let fill = ui.visuals().widgets.inactive.weak_bg_fill;
        let shape = egui::epaint::RectShape::filled(around, radius, fill);
        ui.painter().set(backdrop, shape);
    }
    if at.focused {
        // The keyboard is on the list, and shows on this line of it.
        focus::note_as(ui, ui.unique_id(), around, Ring::Own);
        let ring = focus::stroke(ui);
        ui.painter()
            .rect_stroke(around, radius, ring, StrokeKind::Inside);
    }
    if at.reveal {
        // At once: a held arrow key would outrun a glide.
        // Up and down only: a line is as wide as its list.
        let down = Rect::from_x_y_ranges(ui.clip_rect().x_range(), around.y_range());
        ui.scroll_to_rect_animation(down, None, ScrollAnimation::none());
    }
    let ignored = r.ignorable && ignore(ui, &r, id, rect, at, pointed);
    let keyed = match at.press {
        Some(Press::Tick) => r.flipped().map(Click::Tick),
        Some(Press::Open) if r.openable => Some(Click::Open),
        _ => None,
    };
    if let Some(on) = boxed {
        return Some(Click::Tick(on));
    }
    if ignored {
        return Some(Click::Ignore);
    }
    let opened = open.is_some_and(|o| o.clicked());
    opened.then_some(Click::Open).or(keyed)
}

/// "Ignore…" at the end of the line `rect`. Screen readers find it on
/// every line; it shows while the pointer or the keyboard is on the line,
/// and Tab stops at the one of the line the keys act on, not at every
/// line's. True once picked.
fn ignore(ui: &mut Ui, r: &Row<'_>, id: Id, rect: Rect, at: At, pointed: bool) -> bool {
    let pal = Palette::of(ui.ctx());
    let room = Rect::from_min_max(pos2(rect.right() - IGNORE_ROOM, rect.top()), rect.max);
    let sense = if at.current {
        Sense::click()
    } else {
        Sense::CLICK
    };
    let button = ui
        .interact(room, id, sense)
        .on_hover_cursor(CursorIcon::PointingHand);
    button.widget_info(|| WidgetInfo::labeled(Role::Button, true, r.named("Ignore", "…")));
    if at.to_ignore {
        button.request_focus();
    }
    hold_arrows(ui, &button);
    let color = if button.hovered() { pal.ink } else { pal.route };
    let font = FontId::proportional(13.0);
    let words = ui.painter().layout_no_wrap("Ignore…".into(), font, color);
    let end = room.right_center() - vec2(4.0, 0.0);
    let drawn = Align2::RIGHT_CENTER.anchor_size(end, words.size());
    // Inside the line's own box.
    let ring = drawn.expand2(vec2(4.0, 0.0));
    focus::note_as(ui, id, ring, Ring::Own);
    if pointed || at.focused || button.has_focus() {
        ui.painter().galley(drawn.min, words, color);
        if button.has_focus() {
            focus::around(ui, ring);
        }
    }
    button.clicked()
}

/// Draws a line's box at the start of its first row, at `at`. Returns
/// true to tick it or false to untick it once clicked. A box under an
/// unticked folder takes no clicks. It takes no keyboard either: Space
/// ticks the line the keyboard is on.
fn tick_box(
    ui: &mut Ui,
    at: egui::Pos2,
    id: Id,
    tick: Tick,
    color: Color32,
    name: impl Fn() -> String,
) -> Option<bool> {
    let pal = Palette::of(ui.ctx());
    let row = ui
        .ctx()
        .fonts_mut(|f| f.row_height(&FontId::monospace(TEXT)));
    let hit = Rect::from_min_size(at, vec2(BOX_ROOM, row.max(BOX)));
    let mark = Rect::from_center_size(pos2(at.x + BOX / 2.0 + 1.0, hit.center().y), vec2(BOX, BOX));
    let enabled = tick != Tick::Under;
    let r = if enabled {
        ui.interact(hit, id, Sense::CLICK)
            .on_hover_cursor(CursorIcon::PointingHand)
    } else {
        ui.interact(hit, id, Sense::hover())
    };
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, tick == Tick::On, name()));
    let r = r.tip(match tick {
        Tick::On => "Untick to leave it as it is this time.",
        Tick::Off => "Tick to include it.",
        Tick::Under => "The folder it is in is unticked.",
    });
    let edge = match (enabled, r.hovered()) {
        (true, true) => color,
        (true, false) => pal.muted(),
        (false, _) => pal.muted().gamma_multiply(0.5),
    };
    tick_mark::draw(ui, mark, BOX, tick == Tick::On, color, edge);
    r.clicked().then_some(tick != Tick::On)
}
