//! A file of a preview open in the viewer beside the other computer's
//! copy: what differs, marked and counted.

use super::super::{SIZE, sample_preview};
use super::{FakeBackend, shot, shot_at};
use egui_kittest::kittest::Queryable;
use project_transfer::core::TransferState;
use project_transfer::model::ThemeChoice;
use project_transfer::net::FilePart;
use project_transfer::transfer::projects::now_ms;
use project_transfer::viewer::{Copies, FileAsk, FileView, Shown};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const HERE: &str = "# Garden notes

Beds are 1.2 m wide and 4 m long.
Water the tomatoes every second evening.
Feed the squash once a fortnight.

## Spring
- Sow peas along the north fence.
- Start chillies indoors in March.
- Harden off seedlings for a week.

## Summer
- Net the brassicas against white butterflies.
- Pinch out tomato side shoots.
- Lift garlic once the leaves yellow.
";

/// The other copy: one line changed, one gone, one added.
fn there() -> String {
    HERE.replace("every second evening", "every evening in a heatwave")
        .replace("- Start chillies indoors in March.\n", "")
        .replace(
            "- Lift garlic",
            "- Thin the carrots after rain.\n- Lift garlic",
        )
}

/// A longer pair, with lines wider than a copy's half of the window, a few
/// differences of each kind and one far below the rest.
fn long() -> [String; 2] {
    let line = |n: usize| {
        let more = [
            "",
            ", which is the bed by the shed and gets the sun from noon on",
        ];
        format!("Bed {n}: water it every second evening{}.", more[n % 7 / 6])
    };
    let here: Vec<String> = (1..=640).map(line).collect();
    let mut there = here.clone();
    for n in [30, 31, 32, 118, 263, 264, 589] {
        there[n] = there[n].replace("second", "third");
    }
    there.drain(180..196);
    there.splice(
        396..396,
        (1..=9).map(|n| format!("New bed {n}: nothing in it yet.")),
    );
    [here, there].map(|t| t.join("\n"))
}

/// Lines far wider than a copy, two of which change far to the right.
fn wide() -> [String; 2] {
    let line = |n: usize| {
        let more = (0..40).map(|k| format!("\"key{k}\": \"value {n}-{k}\""));
        format!("{{{}}}", more.collect::<Vec<_>>().join(", "))
    };
    let here: Vec<String> = (1..=300).map(line).collect();
    let mut there = here.clone();
    there[150] = there[150].replace("value 151-38", "value seeds");
    there[153] = there[153].replace("\"key38\": \"value 154-38\", ", "");
    there[240] = line(1_000);
    [here, there].map(|t| t.join("\n"))
}

/// Many differences, each a few lines from the next.
fn many() -> [String; 2] {
    let here: Vec<String> = (1..=1_500).map(|n| format!("Bed {n}: beans")).collect();
    let mut there = here.clone();
    for n in (7..1_420).step_by(14) {
        there[n] = there[n].replace("beans", "peas");
    }
    [here, there].map(|t| t.join("\n"))
}

fn viewing(theme: ThemeChoice, texts: [String; 2]) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    let part = |t: &str, ago_ms: i64| {
        Some(Ok(FilePart {
            size: t.len() as u64,
            mtime_ms: now_ms() - ago_ms,
            bytes: t.as_bytes().to_vec(),
        }))
    };
    let [here, there] = texts;
    let shown = Shown::build(part(&here, 180_000), part(&there, 7_200_000));
    fake.update(|s| {
        s.me.theme = theme;
        s.transfer = TransferState::Ready(sample_preview(s));
        s.file_view = Some(FileView {
            ask: FileAsk {
                peer: uuid::Uuid::from_u128(2),
                project: uuid::Uuid::from_u128(10),
                folder: uuid::Uuid::from_u128(20),
                local_root: PathBuf::from("/Users/jdoe/Dev/garden-planner/app"),
                rel: "notes.md".into(),
                copies: Copies::Both,
            },
            opened: 1,
            shown: Some(Arc::new(shown)),
        })
    });
    fake
}

pub fn all(dir: &Path) {
    let short = |theme| viewing(theme, [HERE.to_string(), there()]);
    shot(dir, "47-viewer", short(ThemeChoice::Dark), |_| {});
    shot(dir, "47b-viewer-light", short(ThemeChoice::Light), |_| {});
    // Text at 200% in the smallest window lays out as in one this size.
    for (name, theme, size) in [
        ("47c-viewer-long", ThemeChoice::Dark, SIZE),
        ("47d-viewer-long-light", ThemeChoice::Light, SIZE),
        ("47e-viewer-long-short", ThemeChoice::Dark, [600.0, 400.0]),
        (
            "47f-viewer-long-shortest",
            ThemeChoice::Light,
            [450.0, 300.0],
        ),
    ] {
        shot_at(dir, name, viewing(theme, long()), size, |_| {});
    }
    // Both copies read the same up to what changes far to the right.
    for (name, size) in [
        ("47g-viewer-wide", SIZE),
        ("47h-viewer-wide-short", [600.0, 400.0]),
    ] {
        let f = viewing(ThemeChoice::Dark, wide());
        shot_at(dir, name, f, size, |_| {});
    }
    // Marks a few points apart, and the difference one is at.
    let f = viewing(ThemeChoice::Light, many());
    shot(dir, "47i-viewer-many", f, |h| {
        h.get_by_label("Next difference").click();
        h.run_ok();
    });
}
