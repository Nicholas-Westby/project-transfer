//! A file of a preview open in the viewer beside the other computer's
//! copy: what differs, marked and counted.

use super::super::{SIZE, sample_preview};
use super::{FakeBackend, shot, shot_at};
use egui_kittest::kittest::Queryable;
use project_transfer::core::TransferState;
use project_transfer::model::{Direction, ThemeChoice};
use project_transfer::net::FilePart;
use project_transfer::transfer::projects::now_ms;
use project_transfer::viewer::{Copies, FileAsk, FileView, Opener, Shown};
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

/// A paragraph on one line, a few words of which are others, and data of
/// which one value is.
fn prose() -> [String; 2] {
    let tasks = [
        "Water the tomatoes every second evening",
        "tie the beans up once they reach the second wire",
        "sow lettuce in the shade of the peas",
        "leave the hose by the shed for whoever comes next",
    ];
    let more = (1..=28).map(|n| format!("On day {n}, {}.", tasks[n % 4].to_lowercase()));
    let first = format!("{}. {}", tasks[0], more.collect::<Vec<_>>().join(" "));
    let beds = (1..=60).map(|n| format!("{{\"bed\":{n},\"rows\":4,\"dry\":false}}"));
    let data = format!("[{}]", beds.collect::<Vec<_>>().join(","));
    let last = "Ask before you cut the hedge: there may still be a nest in it. \
                It is trimmed in September, after the last of the birds have left.";
    let here = format!("# What to do in July\n\n{first}\n\n{last}\n\n{data}\n");
    let there = here
        .replacen("every second evening", "every evening in a heatwave", 1)
        .replace("on day 3,", "on day 3 or 4,")
        .replace(
            "On day 21, tie the beans up",
            "On day 21, tie the runner beans up",
        )
        .replace("in September", "in late August")
        .replace("\"bed\":37,\"rows\":4", "\"bed\":37,\"rows\":6");
    [here, there]
}

/// Data on one line that is longer than one row shows of it, with a change on
/// either side of where that ends.
fn cut() -> [String; 2] {
    let bed = |n, rows| format!("\"bed\":{n},\"rows\":{rows}");
    let beds = (1..=100).map(|n| format!("{{{},\"dry\":false}}", bed(n, 4)));
    let here = format!("# Beds\n[{}]\n", beds.collect::<Vec<_>>().join(","));
    let there = here
        .replace(&bed(7, 4), &bed(7, 6))
        .replace(&bed(90, 4), &bed(90, 5));
    [here, there]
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
                opener: Opener::Preview(Direction::Push),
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
    // Lines that go on in the next row, what is the same in them folded.
    for (name, theme, size) in [
        ("47j-viewer-prose", ThemeChoice::Dark, SIZE),
        ("47k-viewer-prose-light", ThemeChoice::Light, SIZE),
        ("47l-viewer-prose-short", ThemeChoice::Dark, [600.0, 400.0]),
    ] {
        shot_at(dir, name, viewing(theme, prose()), size, |_| {});
    }
    // One of them opened, and the difference after it.
    let f = viewing(ThemeChoice::Dark, prose());
    shot(dir, "47m-viewer-unfolded", f, |h| {
        let folds = h.query_all_by_label_contains(" characters the same in line 3");
        folds.into_iter().next().expect("a fold").click();
        h.run_ok();
        h.get_by_label("Next difference").click();
        h.run_ok();
    });
    // Each line on one row.
    for (name, texts, size) in [
        ("47n-viewer-unwrapped", wide(), SIZE),
        ("47o-viewer-prose-unwrapped", prose(), SIZE),
        ("47x-viewer-cut", cut(), SIZE),
        ("47x-viewer-cut-450x300", cut(), [450.0, 300.0]),
    ] {
        let f = viewing(ThemeChoice::Dark, texts);
        f.update(|s| s.me.unwrapped = true);
        shot_at(dir, name, f, size, |_| {});
    }
    // Marks a few points apart, and the difference one is at.
    let f = viewing(ThemeChoice::Light, many());
    shot(dir, "47i-viewer-many", f, |h| {
        h.get_by_label("Next difference").click();
        h.run_ok();
    });
}
