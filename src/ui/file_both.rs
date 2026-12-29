//! Two copies of a text side by side, with the buttons that go from one
//! difference to the next over them: where they are from frame to frame,
//! and how their lines are laid out.

use super::file_diffs::{self, Stand};
use super::file_layout::{Key, Layout};
use super::file_line::ROW;
use super::file_pair::{Two, side_by_side};
use super::file_panes;
use super::file_place::{Place, Top};
use super::file_room::Room;
use egui::{Id, Ui};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Two copies as they were last drawn.
#[derive(Clone)]
struct Last {
    /// The opening of the viewer it is of. Each starts anew, even one of a
    /// file opened before.
    opened: u64,
    room: Room,
    layout: Arc<Layout>,
    /// Where someone moved them, and what they had at the top there.
    moved: Option<(Place, Top)>,
    /// The difference they were at.
    at: Option<usize>,
    /// The stretches that are open.
    open: BTreeSet<Key>,
}

fn id() -> Id {
    Id::unique("two copies as they were last drawn")
}

fn last(ui: &Ui, opened: u64) -> Option<Last> {
    let last: Option<Last> = ui.data(|d| d.get_temp(id()));
    last.filter(|l| l.opened == opened)
}

/// What is taken at the right of the two copies of the opening `opened`, for
/// what goes over them.
pub fn beside(ui: &Ui, opened: u64) -> f32 {
    last(ui, opened).map_or(0.0, |l| l.room.beside())
}

/// Draws `two` in `tall` points with the buttons over them, after `sentence`
/// if it goes there. They are where someone moved them, or at the first
/// difference until someone does.
pub fn show(ui: &mut Ui, two: &Two<'_>, sentence: Option<&str>, tall: f32) {
    let bottom = ui.cursor().top() + tall;
    let known = last(ui, two.opened);
    let first = known.is_none();
    let mut was = known.unwrap_or_else(|| {
        let open = BTreeSet::new();
        let (room, layout) = Room::new(ui, two, tall, &open);
        let top = file_panes::top_of(ui, two.opened);
        let moved = top.map(|top| (Place::default(), top.beside(two.lines.rows)));
        Last {
            opened: two.opened,
            // It is worked out anew below.
            layout: Arc::default(),
            room,
            moved,
            at: None,
            open,
        }
        .laid_out(ui, two, room, layout)
    });
    let place = was.place(ui, two);
    let stand = Stand {
        lines: &two.lines,
        whose: two.whose,
        room: &was.room,
        layout: &was.layout,
        place,
    };
    let to = file_diffs::bar(ui, &stand, sentence);
    let left = (bottom - ui.cursor().top()).max(2.0 * ROW);
    let (room, layout) = Room::new(ui, two, left, &was.open);
    let anew = room != was.room || !Arc::ptr_eq(&layout, &was.layout);
    if anew {
        was = was.laid_out(ui, two, room, layout);
    }
    // What goes over them was drawn without knowing how wide they are. The
    // frame a sheet opens in goes unseen: the next has it right.
    if (anew || first) && ui.is_visible() {
        super::rows::again(ui.ctx(), "the copies got other room");
    }
    let mut place = was.place(ui, two);
    if let Some(n) = to {
        place = place.gone_to(ui, two, &was.room, &was.layout, n);
    }
    let went = side_by_side(ui, two, place, &was.room, &was.layout);
    // A button's place wins over where the panes were.
    let next = if to.is_some() { place } else { went.place };
    // In the frame the sheet opens in, which goes unseen, nobody moved them:
    // only their room was another.
    if ui.is_visible() && (next != was.place(ui, two) || went.fold.is_some()) {
        was.moved = Some((next, Top::of(&was.layout, next.offset.y)));
        if let Some(fold) = went.fold
            && !was.open.remove(&fold)
        {
            was.open.insert(fold);
        }
        // What was drawn before the lines moved catches up.
        ui.ctx().request_repaint();
    }
    was.at = next.at(&was.layout.runs, was.room.view());
    ui.data_mut(|d| d.insert_temp(id(), was));
}

impl Last {
    /// Where the copies are.
    fn place(&self, ui: &Ui, two: &Two<'_>) -> Place {
        match self.moved {
            Some((place, _)) => place,
            None => Place::opening(ui, two, &self.room, &self.layout),
        }
    }

    /// The same copies in other room, or with their lines laid out anew.
    fn laid_out(mut self, ui: &Ui, two: &Two<'_>, room: Room, layout: Arc<Layout>) -> Last {
        if let Some((place, top)) = &mut self.moved
            && !Arc::ptr_eq(&layout, &self.layout)
        {
            *place = place.relaid(ui, two, &room, &layout, (*top, self.at));
        }
        Last {
            room,
            layout,
            ..self
        }
    }
}
