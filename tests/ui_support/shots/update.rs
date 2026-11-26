//! Updating: the top bar's button, the question before an update, and the
//! Updates part of Settings in each state.

use super::{FakeBackend, FixedPicker, shot};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{UpdateState, UpdateStep};
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;

fn with(update: UpdateState) -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(|s| s.update = update);
    f
}

fn settings(h: &mut Harness<'static, App>) {
    h.get_by_label("Settings").click_accesskit();
}

fn ask(h: &mut Harness<'static, App>) {
    h.get_by_label("Update to v0.1.95").click_accesskit();
}

pub fn all(dir: &Path) {
    let none = |_: &mut Harness<'static, App>| {};
    let available = UpdateState::Available("0.1.95".into());
    shot(dir, "24-update-available", with(available.clone()), none);
    let light = with(available.clone());
    light.update(|s| s.me.theme = ThemeChoice::Light);
    shot(dir, "24a-update-available-light", light, none);
    shot(dir, "24b-update-confirm", with(available.clone()), ask);
    shot(
        dir,
        "24c-update-settings-available",
        with(available.clone()),
        settings,
    );
    let building = UpdateState::Updating {
        version: "0.1.95".into(),
        step: UpdateStep::Building,
        detail: "Compiling wgpu-core v27.0.3".into(),
    };
    shot(dir, "24d-update-building", with(building.clone()), none);
    shot(
        dir,
        "24e-update-settings-building",
        with(building),
        settings,
    );
    let failed = UpdateState::Failed {
        version: "0.1.95".into(),
        reason: "The installer stopped (error: could not compile `ring` (lib) due to 2 \
                 previous errors). Its output is in update.log in the log folder."
            .into(),
    };
    shot(
        dir,
        "24f-update-settings-failed",
        with(failed.clone()),
        settings,
    );
    shot(dir, "24g-update-confirm-after-failure", with(failed), ask);
    let unable = "Updating needs Rust, which this computer doesn't have. Install it from \
                  rustup.rs, then reopen Project Transfer.";
    shot(
        dir,
        "24h-update-settings-unable",
        with(UpdateState::Unable(unable.into())),
        settings,
    );
    let at_ms = project_transfer::transfer::projects::now_ms() - 120_000;
    let latest = with(UpdateState::Latest { at_ms });
    shot(dir, "24i-update-settings-latest", latest, settings);

    // The smallest window `main` allows, where the top bar is tightest:
    // with the usual names, then with ones that leave less room.
    smallest(dir, "24j-update-available-smallest", with(available), None);
    smallest(dir, "24k-update-crowded", crowded(), Some("Workshop Mac"));
    smallest(
        dir,
        "24l-update-no-room",
        crowded(),
        Some("Workshop MacBook Pro"),
    );
}

/// An update on offer, with the selected computer offline under a long name.
fn crowded() -> Arc<FakeBackend> {
    let f = with(UpdateState::Available("0.1.95".into()));
    f.update(|s| {
        let picked = s.selected_peer;
        if let Some(p) = s.peers.iter_mut().find(|p| Some(p.peer.id) == picked) {
            p.peer.name = "Upstairs Windows Desktop".into();
            p.online = false;
            p.last_seen_ms = Some(project_transfer::transfer::projects::now_ms() - 3 * 3_600_000);
        }
    });
    f
}

fn smallest(dir: &Path, name: &str, f: Arc<FakeBackend>, me: Option<&str>) {
    if let Some(me) = me {
        f.update(|s| s.me.name = me.into());
    }
    let size = super::super::SMALLEST;
    let mut h = super::super::build(f, Box::new(FixedPicker), size, 2.0, true);
    h.run_ok();
    let img = h.render().expect("render");
    img.save(dir.join(format!("{name}.png"))).expect("save png");
}
