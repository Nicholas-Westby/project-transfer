//! A file of a preview open in the viewer beside the other computer's
//! copy: what differs, marked and counted.

use super::super::sample_preview;
use super::{FakeBackend, shot};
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

fn viewing(theme: ThemeChoice) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    let part = |t: &str, ago_ms: i64| {
        Some(Ok(FilePart {
            size: t.len() as u64,
            mtime_ms: now_ms() - ago_ms,
            bytes: t.as_bytes().to_vec(),
        }))
    };
    let shown = Shown::build(part(HERE, 180_000), part(&there(), 7_200_000));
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
    shot(dir, "47-viewer", viewing(ThemeChoice::Dark), |_| {});
    shot(dir, "47b-viewer-light", viewing(ThemeChoice::Light), |_| {});
}
