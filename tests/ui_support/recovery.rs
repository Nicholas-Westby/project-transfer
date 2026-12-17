use super::FakeBackend;
use project_transfer::recovery::{Listing, Version};
use std::sync::Arc;

/// The seeded window with three saved versions in its recovery history.
pub fn seeded() -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| {
        let project = &s.projects[0];
        let mut list = Listing::default();
        let saved = [
            ("src/Calendar.cs", 12_380, false),
            ("assets/layout.svg", 145_200, true),
            ("README.md", 2_400, false),
        ];
        for (i, (rel, size, removed)) in saved.into_iter().enumerate() {
            // Read as the store reads it: not all its fields are public.
            let v = serde_json::json!({
                "id": i + 1,
                "project": project.name,
                "root": project.folders[0].local_path,
                "rel": rel,
                "removed": removed,
                "size": size,
                "saved_ms": 1_797_516_000_000_i64 - 600_000 * i as i64,
                "modified_ms": 0,
                "executable": false,
            });
            let v: Version = serde_json::from_value(v).unwrap();
            list.versions.push(Arc::new(v));
            list.used += size;
        }
        s.recovery = Some(Arc::new(list));
    });
    f
}
