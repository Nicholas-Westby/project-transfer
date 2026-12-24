//! Small windows and zoom: layout is in points, so a window at 150 or 200
//! percent lays out like one that much smaller. At 900x600, 733x480 (the
//! usual window at 150%) and 550x360 (at 200%) nothing is cut off or drawn
//! over something else; at 450x300 (the smallest window at 200%) every
//! stop can still be reached and shows once it has the keyboard, and what a
//! sheet says fits its width (reflow.rs). The sheets about runs and what other
//! computers ask are in small_windows_sheets.rs.

use crate::ui_support::a11y::{dialogs, focused, focused_name, name, nodes};
use crate::ui_support::batch::{id, push_batch};
use crate::ui_support::compact::{compact, crowded, every_kind};
use crate::ui_support::{
    FakeBackend, NoPicker, build, sample_preview, with_older_pairing, with_pair_again_prompt,
};
use egui::accesskit::Role;
use egui::{Id, Key, LayerId, Order, Pos2, Rect, WidgetRect};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use project_transfer::core::{OutgoingPairView, PairState, TransferState, UiState};
use project_transfer::scratchpad::{Entry, Note};
use project_transfer::transfer::projects::now_ms;
use project_transfer::ui::App;
use project_transfer::viewer::{Copies, FileAsk, FileView, Shown};
use std::sync::Arc;

pub(super) type H = Harness<'static, App>;

const SIZES: [[f32; 2]; 3] = [[900.0, 600.0], [733.0, 480.0], [550.0, 360.0]];
pub(super) const SMALLEST_ZOOMED: [f32; 2] = [450.0, 300.0];

/// A screen: how the state is set, and what is clicked to reach it.
pub(super) struct Screen {
    pub name: &'static str,
    pub set: fn(&mut UiState),
    /// By name, or with a `*` at its end by how the name starts.
    pub open: &'static [&'static str],
}

pub(super) fn none(_: &mut UiState) {}

fn preview(s: &mut UiState) {
    s.transfer = TransferState::Ready(sample_preview(s));
}

/// A project of five folders: the preview is long in any window.
fn five_folders(s: &mut UiState) {
    let mut p = sample_preview(s);
    for i in 0..3 {
        let mut f = p.folders[1].clone();
        f.name = format!("data-{i}");
        p.folders.push(f);
    }
    s.transfer = TransferState::Ready(p);
}

fn batch(s: &mut UiState) {
    s.transfer = TransferState::Batch(push_batch(s));
}

fn viewer(s: &mut UiState) {
    preview(s);
    let text = (1..=150).map(|n| format!("line {n}\n")).collect::<String>();
    let part = || {
        Some(Ok(project_transfer::net::FilePart {
            size: text.len() as u64,
            mtime_ms: 0,
            bytes: text.clone().into_bytes(),
        }))
    };
    s.file_view = Some(FileView {
        ask: FileAsk {
            peer: id(2),
            project: id(10),
            folder: id(20),
            local_root: "/Users/jdoe/Dev/garden-planner/app".into(),
            rel: "README.md".into(),
            copies: Copies::Both,
        },
        opened: 1,
        shown: Some(Arc::new(Shown::build(part(), part()))),
    });
}

/// A note that takes more room than any of these windows has.
fn long_note(s: &mut UiState) {
    let from = &s.peers[0].peer;
    s.scratchpad = vec![Entry {
        id: id(20),
        from: Some(from.id),
        sender: Some(from.name.clone()),
        at_ms: 0,
        note: Note {
            name: "Garden plan".into(),
            text: "Water the tomatoes every second evening.\n".repeat(80),
        },
    }]
    .into();
}

/// The same with links, one cut short and more than are listed at once.
fn note_with_links(s: &mut UiState) {
    long_note(s);
    let mut notes = s.scratchpad.to_vec();
    let long = "tomatoes/".repeat(60);
    let each = |n| format!("https://beds.example/{n}/{long}\n");
    notes[0].note.text += &(1..=5).map(each).collect::<String>();
    s.scratchpad = notes.into();
}

/// With time running out, which is when its answer matters most.
fn code_check(s: &mut UiState) {
    s.pairing = Some(OutgoingPairView {
        target_name: "Desktop Swift Heron".into(),
        code: Some("481 205".into()),
        state: PairState::Confirm,
        other_accepted: false,
        answer_by_ms: Some(now_ms() + 20_500),
    });
}

/// The longest request to pair there is, in a hurry too.
fn pair_again_prompt(s: &mut UiState) {
    with_pair_again_prompt(s);
    s.pair_prompt.as_mut().unwrap().answer_by_ms = Some(now_ms() + 20_500);
}

pub(super) const SCREENS: &[Screen] = &[
    Screen {
        name: "main window",
        set: none,
        open: &[],
    },
    Screen {
        name: "commands of every kind",
        set: every_kind,
        open: &[],
    },
    Screen {
        name: "crowded commands",
        set: crowded,
        open: &[],
    },
    Screen {
        name: "compact commands",
        set: compact,
        open: &["API token · Desktop Swift Heron", "Fetch dependencies"],
    },
    Screen {
        name: "compact remote commands",
        set: compact,
        open: &[
            "Desktop Swift Heron, choose a computer",
            "Remote commands on Desktop Swift Heron…",
            "Tail logs in ops",
        ],
    },
    Screen {
        name: "Settings",
        set: none,
        open: &["Settings"],
    },
    Screen {
        name: "Help",
        set: none,
        open: &["Help"],
    },
    Screen {
        name: "Scratchpad",
        set: none,
        open: &["Scratchpad"],
    },
    Screen {
        name: "Scratchpad with a long note",
        set: long_note,
        open: &["Scratchpad (1)"],
    },
    Screen {
        name: "Scratchpad with links",
        set: note_with_links,
        open: &["Scratchpad (1)"],
    },
    Screen {
        name: "Every link of a note",
        set: note_with_links,
        open: &["Scratchpad (1)", "All links (5)"],
    },
    Screen {
        name: "Add command",
        set: none,
        open: &["Add command"],
    },
    Screen {
        name: "Compare project",
        set: none,
        open: &[
            "Add command",
            "Built-in commands",
            "Compare project",
            "Desktop Swift Heron",
        ],
    },
    Screen {
        name: "Delete project",
        set: none,
        open: &["Delete project"],
    },
    Screen {
        name: "Computers",
        set: none,
        open: &[
            "Desktop Swift Heron, choose a computer",
            "Manage paired computers…",
        ],
    },
    Screen {
        name: "pair again",
        set: with_older_pairing,
        open: &[
            "Desktop Swift Heron, choose a computer",
            "Pair Desktop Swift Heron again…",
        ],
    },
    Screen {
        name: "code check",
        set: code_check,
        open: &[],
    },
    Screen {
        name: "request to pair again",
        set: pair_again_prompt,
        open: &[],
    },
    Screen {
        name: "preview",
        set: preview,
        open: &[],
    },
    Screen {
        name: "preview of five folders",
        set: five_folders,
        open: &[],
    },
    Screen {
        name: "Explain a path",
        set: preview,
        open: &["Explain a path…"],
    },
    Screen {
        name: "Ignore files",
        set: preview,
        open: &["Ignore files…"],
    },
    Screen {
        name: "batch preview",
        set: batch,
        open: &[],
    },
    Screen {
        name: "file viewer",
        set: viewer,
        open: &[],
    },
];

pub(super) fn at(screen: &Screen, size: [f32; 2]) -> H {
    let fake = FakeBackend::seeded();
    fake.update(screen.set);
    let mut h = build(fake, Box::new(NoPicker), size, 1.0, false);
    for label in screen.open {
        // The opener, not a menu of the same name.
        let named = |name: String| match label.strip_suffix('*') {
            Some(start) => name.starts_with(start),
            None => name == *label,
        };
        h.get_by(|n| n.role() != Role::Menu && n.label().is_some_and(named))
            .click_accesskit();
        h.run_ok();
    }
    h
}

/// Where `n` is drawn, if it has a place.
fn rect(n: &Node<'_>) -> Option<Rect> {
    let b = n.accesskit_node().bounding_box()?;
    let at = |x: f64, y: f64| Pos2::new(x as f32, y as f32);
    Some(Rect::from_min_max(at(b.x0, b.y0), at(b.x1, b.y1)))
}

/// All there is to read and use on the top layer, with where it is.
pub(super) fn shown(h: &H) -> Vec<(Rect, Node<'_>)> {
    let top = dialogs(h).pop();
    nodes(h)
        .into_iter()
        .filter(|n| match &top {
            Some(d) => n.accesskit_node().is_descendant_of(&d.accesskit_node()),
            None => true,
        })
        .filter_map(|n| Some((rect(&n).filter(|r| r.width() > 0.0)?, n)))
        .collect()
}

/// What is wrong with `h` in a window `size`: what runs past its sides,
/// a sheet that runs past its bottom, controls drawn over each other.
fn faults(h: &H, size: [f32; 2]) -> Vec<String> {
    let window = Rect::from_min_size(Pos2::ZERO, size.into());
    let mut out = Vec::new();
    let top = dialogs(h).pop();
    // Its node doesn't say where a sheet is, but egui does.
    let sheet = h.ctx.memory(|m| m.area_rect(m.top_modal_layer()?.id));
    assert_eq!(sheet.is_some(), top.is_some(), "{sheet:?}");
    if let Some(r) = sheet.filter(|r| !window.expand(0.5).contains_rect(*r)) {
        out.push(format!("the sheet is at {r:?}"));
    }
    for (r, n) in &shown(h) {
        if r.left() < -0.5 || r.right() > size[0] + 0.5 {
            out.push(format!("{} runs past a side: {r:?}", name(n)));
        }
    }
    out.extend(overlaps(h, top.is_some()));
    out
}

/// Controls of the top layer whose visible parts overlap, one not inside
/// the other (a list holds its line's "Ignore…", text a button in it).
fn overlaps(h: &H, sheet: bool) -> Vec<String> {
    let modal = h.ctx.memory(|m| m.top_modal_layer());
    let stops: Vec<(Id, Rect)> = h.ctx.viewport(|v| {
        let all = &v.prev_pass.widgets;
        let layers: Vec<LayerId> = match (sheet, modal) {
            (true, Some(top)) => vec![top],
            (true, None) => Vec::new(),
            (false, _) => all
                .layer_ids()
                .filter(|l| l.order == Order::Background)
                .collect(),
        };
        let stop = |w: &&WidgetRect| w.enabled && w.sense.is_focusable();
        let visible = |w: &WidgetRect| (w.id, w.interact_rect);
        layers
            .iter()
            .flat_map(|l| {
                all.get_layer(*l)
                    .filter(stop)
                    .map(visible)
                    .collect::<Vec<_>>()
            })
            .filter(|(_, r)| r.width() > 0.0 && r.height() > 0.0)
            .collect()
    });
    let mut out = Vec::new();
    for (i, (a, ra)) in stops.iter().enumerate() {
        for (b, rb) in &stops[i + 1..] {
            let both = ra.intersect(*rb);
            let inside = ra.contains_rect(*rb) || rb.contains_rect(*ra);
            if both.width() > 1.0 && both.height() > 1.0 && !inside {
                out.push(format!("{a:?} at {ra:?} and {b:?} at {rb:?} overlap"));
            }
        }
    }
    out
}

#[test]
fn nothing_is_cut_off_or_drawn_over_in_a_small_or_zoomed_window() {
    nothing_cut_off(SCREENS);
}

pub(super) fn nothing_cut_off(screens: &[Screen]) {
    let mut all = Vec::new();
    for size in SIZES {
        for screen in screens {
            let h = at(screen, size);
            for f in faults(&h, size) {
                all.push(format!("{}, {}x{}: {f}", screen.name, size[0], size[1]));
            }
        }
    }
    assert!(all.is_empty(), "{}", all.join("\n"));
}

/// Fails unless what has the keyboard shows in the window: a control
/// whole, or, one wider or taller than the area it is in, enough of it to
/// read and use; text that scrolls, what shows of it.
fn in_sight(h: &H, tag: &str, size: [f32; 2]) -> Option<String> {
    let id = h.ctx.memory(|m| m.focused())?;
    let r = h.ctx.read_response(id)?;
    let node = focused(h)?;
    let text = node.accesskit_node().role() == Role::ScrollView;
    let at = if text { node.rect() } else { r.rect };
    let shows = if text { at } else { r.interact_rect };
    let window = Rect::from_min_size(Pos2::ZERO, size.into()).expand(0.5);
    let tall = shows.height() + 1.0 >= at.height().min(TALL_ENOUGH);
    let wide = shows.width() + 1.0 >= at.width().min(WIDE_ENOUGH);
    let fine = tall && wide && window.contains_rect(shows);
    (!fine).then(|| format!("{tag}: {} at {at:?} shows {shows:?}", focused_name(h)))
}

/// Of a control wider or taller than its area, what shows of it is
/// enough: a few words across, two lines down.
const WIDE_ENOUGH: f32 = 120.0;
const TALL_ENOUGH: f32 = 40.0;

#[test]
fn every_stop_can_be_reached_and_seen_in_the_smallest_window_zoomed() {
    every_stop_seen(SCREENS);
}

pub(super) fn every_stop_seen(screens: &[Screen]) {
    let mut all = Vec::new();
    for screen in screens {
        let mut h = at(screen, SMALLEST_ZOOMED);
        let mut first = None;
        for n in 0..200 {
            h.key_press(Key::Tab);
            h.run_ok();
            if let Some(f) = in_sight(&h, &format!("{}, stop {n}", screen.name), SMALLEST_ZOOMED) {
                all.push(f);
            }
            let now = h.ctx.memory(|m| m.focused());
            if n > 0 && now == first {
                break;
            }
            first = first.or(now);
        }
    }
    assert!(all.is_empty(), "{}", all.join("\n"));
}
