//! A text's rows, drawn only where they can be seen. A command may be
//! 16 KiB of one-letter lines, and a proposal ten of them: every row drawn
//! in every frame would slow the sheet to a crawl. A row out of sight
//! takes the room it took when it was last drawn, so what shows is always
//! drawn where it belongs, and a screen reader still hears its words.

use super::super::said;
use egui::cache::{ComputerMut, FrameCache};
use egui::{Id, Rect, Sense, Ui, vec2};
use std::sync::{Arc, Mutex};

/// What a screen reader is told of a row: a name for each piece, and
/// whether the piece is a marker.
pub type Said = Vec<(String, bool)>;

type Heights = Arc<Mutex<Vec<f32>>>;

/// A text's rows, how many, and the width and pixels per point they are
/// drawn at: what each row's height depends on.
type Key = (usize, usize, u32, u32);

#[derive(Default)]
struct Measured;

impl ComputerMut<Key, Heights> for Measured {
    fn compute(&mut self, (_, count, _, _): Key) -> Heights {
        Arc::new(Mutex::new(vec![f32::NAN; count]))
    }
}

/// Whether anything reads the window's tree, such as a screen reader:
/// only then do rows out of sight need their words told.
fn heard(ui: &Ui) -> bool {
    let root = egui::accesskit_root_id();
    ui.ctx().accesskit_node_builder(root, |_| ()).is_some()
}

/// `count` rows of the text `text` (any number that tells texts apart,
/// such as where its lines are kept), each drawn by `draw` while it can
/// be seen, and until it has been drawn once at this width. Out of sight,
/// a row only takes its room, and `said` names its pieces.
pub fn rows(
    ui: &mut Ui,
    text: usize,
    count: usize,
    mut draw: impl FnMut(&mut Ui, usize),
    said: impl Fn(usize) -> Said,
) {
    let wide = ui.available_width();
    let ppp = ui.ctx().pixels_per_point();
    let key = (text, count, wide.to_bits(), ppp.to_bits());
    let heights = ui.memory_mut(|m| {
        let cache = m.caches.cache::<FrameCache<Heights, Measured>>();
        cache.get(key).clone()
    });
    let mut heights = heights.lock().unwrap_or_else(|e| e.into_inner());
    let view = ui.clip_rect();
    let heard = heard(ui);
    // The room of the rows passed over since the last one drawn.
    let mut owed = 0.0;
    for (i, tall) in heights.iter_mut().enumerate() {
        let top = ui.cursor().top() + owed;
        if tall.is_finite() && (top + *tall <= view.top() || top >= view.bottom()) {
            if heard {
                let at = ui.cursor().left_top() + vec2(0.0, owed);
                let rect = Rect::from_min_size(at, vec2(wide, *tall));
                unseen(ui, ui.unique_id().with(("row", text, i)), rect, said(i));
            }
            owed += *tall;
            continue;
        }
        if owed > 0.0 {
            ui.add_space(owed);
            owed = 0.0;
        }
        *tall = ui.push_id(i, |ui| draw(ui, i)).response.rect.height();
    }
    if owed > 0.0 {
        ui.add_space(owed);
    }
}

/// A row out of sight, to a screen reader: its pieces, named, where the
/// row would be. Asked to show one, egui scrolls to it, and it is drawn.
fn unseen(ui: &Ui, id: Id, rect: Rect, pieces: Said) {
    for (n, (name, marker)) in pieces.iter().enumerate() {
        let r = ui.interact(rect, id.with(n), Sense::hover());
        match marker {
            true => said::marker(ui, &r, name),
            false => said::label(&r, name),
        }
    }
}
