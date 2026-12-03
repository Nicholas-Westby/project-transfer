//! The lines of a preview's lists. Each has a box to tick or untick it, or
//! a marker, and a path, which opens its file with a click and offers
//! "Ignore…" while the pointer is on it.

use super::ignore_sheet::Draft;
use super::preview::{Line, Tick};
use super::preview_view::{Lists, Picked};
use super::theme::{CONTROL_RADIUS, Palette};
use super::{tick_mark, widgets};
use crate::transfer::Preview;
use egui::text::LayoutJob;
use egui::{
    Align2, Color32, CursorIcon, FontId, Id, Label, Rect, RichText, Sense, TextFormat, Ui,
    WidgetInfo, WidgetType, pos2, vec2,
};

/// Room kept at the end of every row that can be ignored, so its text
/// never reflows when the button shows.
const IGNORE_ROOM: f32 = 64.0;

/// Room a line's box takes at its start, and the box's side.
const BOX_ROOM: f32 = 20.0;
const BOX: f32 = 12.0;

/// The size of a line's text, which `path_line` and `path_text` set.
const TEXT: f32 = 13.0;

/// Which part of a line was clicked.
enum Click {
    Open,
    Ignore,
    /// Its box: true to tick it, false to untick it.
    Tick(bool),
}

/// What a line shows besides its text.
struct Row {
    job: LayoutJob,
    /// Its box and its list's colour; None for a line whose text starts
    /// with a marker instead.
    tick: Option<(Tick, Color32)>,
    ignorable: bool,
    openable: bool,
}

/// A list's first `shown` lines, under their folder's name when the
/// project has more than one: the paths start inside the folder, as
/// patterns do. Returns what was picked on a line.
pub(super) fn lines(
    ui: &mut Ui,
    p: &Preview,
    items: &[Line],
    shown: usize,
    color: Color32,
    what: Lists,
) -> Option<Picked> {
    let pal = Palette::of(ui.ctx());
    let matches = what == Lists::Matches;
    let multi = p.folders.len() > 1;
    let mut folder = None;
    let mut picked = None;
    for line in items.iter().take(shown) {
        if multi && folder != Some(line.folder) {
            folder = Some(line.folder);
            let name = &p.folders[line.folder].name;
            ui.label(RichText::new(name).small().strong().color(pal.muted()));
        }
        let id = ui.id().with((line.folder, &line.rel));
        let copies = line.copies.filter(|_| !matches);
        let tick = line.tick_rel.as_ref().filter(|_| !matches);
        let job = match tick {
            Some(_) if line.tick != Tick::On => path_text(&line.text, pal.muted()),
            Some(_) => path_text(&line.text, pal.ink),
            None => path_line(&line.text, color, pal.ink),
        };
        let r = Row {
            job,
            tick: tick.map(|_| (line.tick, color)),
            ignorable: !matches && !p.request.send_everything && line.ignorable,
            openable: copies.is_some(),
        };
        match row(ui, r, id) {
            Some(Click::Ignore) => {
                let d = Draft::for_path(&line.rel, line.is_dir);
                picked = Some(Picked::Ignore(Box::new(d)));
            }
            Some(Click::Open) => {
                picked = copies.map(|copies| Picked::Open {
                    folder: line.folder,
                    rel: line.rel.clone(),
                    copies,
                })
            }
            Some(Click::Tick(on)) => {
                picked = tick.map(|rel| Picked::Tick {
                    folder: line.folder,
                    rel: rel.clone(),
                    ticked: on,
                })
            }
            None => {}
        }
    }
    if items.len() > shown {
        widgets::small_muted(ui, format!("And {} more", items.len() - shown));
    }
    picked
}

/// One line. A box at its start ticks or unticks it. An openable one opens
/// with a click anywhere else on it. An ignorable one shows an "Ignore…"
/// button at its end while the pointer is on the row, drawn by hand in
/// room kept for it, so showing it never moves the text or the rows below.
fn row(ui: &mut Ui, r: Row, id: Id) -> Option<Click> {
    if r.tick.is_none() && !r.ignorable && !r.openable {
        ui.label(r.job);
        return None;
    }
    let width = ui.available_width();
    let left = ui.cursor().min.x;
    let backdrop = ui.painter().add(egui::Shape::Noop);
    let room = if r.tick.is_some() { BOX_ROOM } else { 0.0 };
    let text = ui
        .allocate_ui(vec2((width - IGNORE_ROOM).max(0.0), 0.0), |ui| {
            if room == 0.0 {
                return ui.label(r.job);
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(room);
                ui.add(Label::new(r.job).wrap())
            })
            .inner
        })
        .inner
        .rect;
    let rect = Rect::from_min_max(pos2(left, text.top()), pos2(left + width, text.bottom()));
    // Added before the Ignore button, which then wins where they overlap.
    // Mouse only, like the Ignore… button: as Tab stops the lines would be
    // unseen stops, one per file, before the sheet's buttons.
    let open = r.openable.then(|| {
        let past_box = Rect::from_min_max(pos2(left + room, rect.top()), rect.max);
        ui.interact(past_box, id.with("open"), Sense::CLICK)
            .on_hover_cursor(CursorIcon::PointingHand)
    });
    if let Some((tick, color)) = r.tick
        && let Some(on) = tick_box(ui, pos2(left, text.top()), id.with("tick"), tick, color)
    {
        return Some(Click::Tick(on));
    }
    if !ui.rect_contains_pointer(rect) {
        return None;
    }
    let pal = Palette::of(ui.ctx());
    let fill = ui.visuals().widgets.inactive.weak_bg_fill;
    let shape = egui::epaint::RectShape::filled(rect.expand2(vec2(4.0, 1.0)), CONTROL_RADIUS, fill);
    ui.painter().set(backdrop, shape);
    if r.ignorable {
        let room = Rect::from_min_max(pos2(rect.right() - IGNORE_ROOM, rect.top()), rect.max);
        let button = ui
            .interact(room, id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let color = if button.hovered() { pal.ink } else { pal.route };
        let font = FontId::proportional(13.0);
        ui.painter().text(
            room.right_center(),
            Align2::RIGHT_CENTER,
            "Ignore…",
            font,
            color,
        );
        button.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Ignore…"));
        if button.clicked() {
            return Some(Click::Ignore);
        }
    }
    open.filter(|r| r.clicked()).map(|_| Click::Open)
}

/// Draws a line's box at the start of its first row, at `at`. Returns
/// true to tick it or false to untick it once clicked. A box under an
/// unticked folder takes no clicks.
fn tick_box(ui: &mut Ui, at: egui::Pos2, id: Id, tick: Tick, color: Color32) -> Option<bool> {
    let pal = Palette::of(ui.ctx());
    let row = ui
        .ctx()
        .fonts_mut(|f| f.row_height(&FontId::monospace(TEXT)));
    let hit = Rect::from_min_size(at, vec2(BOX_ROOM, row.max(BOX)));
    let mark = Rect::from_center_size(pos2(at.x + BOX / 2.0 + 1.0, hit.center().y), vec2(BOX, BOX));
    let enabled = tick != Tick::Under;
    // Mouse only, like the rest of the line.
    let r = if enabled {
        ui.interact(hit, id, Sense::CLICK)
            .on_hover_cursor(CursorIcon::PointingHand)
    } else {
        ui.interact(hit, id, Sense::hover())
    };
    r.widget_info(|| {
        WidgetInfo::selected(WidgetType::Checkbox, enabled, tick == Tick::On, "Include")
    });
    let r = r.on_hover_text(match tick {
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

/// A list line's text in mono, for a line with a box.
fn path_text(text: &str, ink: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(text, 0.0, TextFormat::simple(FontId::monospace(TEXT), ink));
    job
}

/// A list line with its marker in the signal color and the text in mono.
pub(super) fn path_line(text: &str, marker: Color32, ink: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mono = FontId::monospace(TEXT);
    let mut dot = TextFormat::simple(FontId::proportional(8.0), marker);
    dot.valign = egui::Align::Center;
    job.append("●  ", 0.0, dot);
    job.append(text, 0.0, TextFormat::simple(mono, ink));
    job
}
