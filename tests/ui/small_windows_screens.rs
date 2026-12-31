//! The screens that small_windows.rs and reflow.rs go through.

use super::small_windows::H;
use crate::ui_support::batch::{id, push_batch};
use crate::ui_support::compact::{compact, crowded, every_kind};
use crate::ui_support::continuous::{kept, pull, push, theirs, turn_on};
use crate::ui_support::notes::note;
use crate::ui_support::run_files::until_read;
use crate::ui_support::{
    FakeBackend, NoPicker, build, sample_preview, with_older_pairing, with_pair_again_prompt,
};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Ongoing, OutgoingPairView, PairState, TransferState, UiState};
use project_transfer::model::Direction;
use project_transfer::transfer::projects::now_ms;
use project_transfer::ui::Backend;
use project_transfer::viewer::{Copies, FileAsk, FileView, Opener, Shown};
use std::sync::Arc;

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
            opener: Opener::Preview(Direction::Push),
        },
        opened: 1,
        shown: Some(Arc::new(Shown::build(part(), part()))),
    });
}

/// A note that takes more room than any of these windows has.
fn long_note(s: &mut UiState) {
    let from = &s.peers[0].peer;
    let text = "Water the tomatoes every second evening.\n".repeat(80);
    let sent = note(20, Some((from.id, &from.name)), "Garden plan", &text);
    s.scratchpad = vec![sent].into();
}

/// The same with links, one cut short and more than are listed at once.
fn note_with_links(s: &mut UiState) {
    long_note(s);
    let mut notes = s.scratchpad.to_vec();
    let long = "tomatoes/".repeat(60);
    let each = |n| format!("https://beds.example/{n}/{long}\n");
    notes[0].now.note.text += &(1..=5).map(each).collect::<String>();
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

fn six(s: &mut UiState) {
    kept(s);
    turn_on(s, push());
    turn_on(s, Ongoing { left: 1, ..pull() });
    for at in 0..2 {
        for direction in [Direction::Push, Direction::Pull] {
            let on = theirs(s, at, direction);
            turn_on(s, on);
        }
    }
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
        name: "a continuous push with something in its way",
        set: |s| {
            kept(s);
            let on = Ongoing { left: 2, ..push() };
            turn_on(s, on);
        },
        open: &[],
    },
    Screen {
        name: "six continuous transfers, all shown",
        set: six,
        open: &["Show all continuous transfers"],
    },
    Screen {
        name: "Home with continuous transfers",
        set: six,
        open: &["Home"],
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
    let previews = fake.snapshot().previews;
    let mut h = build(fake, Box::new(NoPicker), size, 1.0, false);
    for label in screen.open {
        // The opener, not a menu of the same name.
        let named = |name: String| match label.strip_suffix('*') {
            Some(start) => name.starts_with(start),
            None => name == *label,
        };
        h.get_by(|n| n.role() != Role::Menu && n.label().is_some_and(named))
            .click_accesskit();
        until_read(&mut h, &previews);
    }
    h
}
