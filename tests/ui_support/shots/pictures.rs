//! Pictures and videos open in the viewer: one alone, and two held against
//! each other in each of the three ways.

use super::super::pictures::{
    both, icon, moving, page, part, plan, plan_cut_short, plan_longer, plan_there, plans, video,
};
use super::super::{SIZE, sample_preview};
use super::{FakeBackend, shot, shot_at};
use egui_kittest::kittest::Queryable;
use project_transfer::core::TransferState;
use project_transfer::model::{Direction, ThemeChoice};
use project_transfer::transfer::projects::now_ms;
use project_transfer::viewer::{Copies, FileAsk, FileView, Got, Opener, Shown};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The viewer over the copies in `shown`, changed a while ago.
fn viewing(theme: ThemeChoice, rel: &str, mut shown: Shown) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    let copies = match (&shown.here, &shown.there) {
        (Some(_), None) if !shown.waiting => Copies::Here,
        (None, _) => Copies::There,
        _ => Copies::Both,
    };
    for (pane, ago_ms) in [(&mut shown.here, 180_000), (&mut shown.there, 7_200_000)] {
        if let Some(Ok(pane)) = pane {
            pane.mtime_ms = now_ms() - ago_ms;
        }
    }
    let rel = rel.to_string();
    fake.update(|s| {
        s.me.theme = theme;
        s.transfer = TransferState::Ready(sample_preview(s));
        s.file_view = Some(FileView {
            ask: FileAsk {
                peer: uuid::Uuid::from_u128(2),
                project: uuid::Uuid::from_u128(10),
                folder: uuid::Uuid::from_u128(20),
                local_root: PathBuf::from("/Users/jdoe/Dev/garden-planner/app"),
                rel,
                copies,
                opener: Opener::Preview(Direction::Push),
            },
            opened: 1,
            shown: Some(Arc::new(shown)),
        })
    });
    fake
}

pub fn all(dir: &Path) {
    use ThemeChoice::{Dark, Light};
    let plans = |theme| viewing(theme, "docs/plan.png", plans());
    shot(dir, "49-pictures", plans(Dark), |_| {});
    shot(dir, "49-pictures-light", plans(Light), |_| {});
    for (name, theme, way, size) in [
        ("49b-pictures-slider", Dark, "Slider", SIZE),
        ("49b-pictures-slider-light", Light, "Slider", SIZE),
        ("49b-pictures-slider-short", Dark, "Slider", [600.0, 400.0]),
        ("49c-pictures-difference", Dark, "Difference", SIZE),
        ("49c-pictures-difference-light", Light, "Difference", SIZE),
        (
            "49c-pictures-difference-shortest",
            Light,
            "Difference",
            [450.0, 300.0],
        ),
    ] {
        shot_at(dir, name, plans(theme), size, |h| {
            h.get_by_label(way).click();
            h.run_ok();
        });
    }
    shot_at(
        dir,
        "49-pictures-shortest",
        plans(Dark),
        [450.0, 300.0],
        |_| {},
    );
    // At their own size, moved to the first place that differs.
    for (name, theme, way, size) in [
        ("49i-pictures-actual", Dark, "Side by side", SIZE),
        ("49i-pictures-actual-light", Light, "Side by side", SIZE),
        ("49i-pictures-actual-slider", Dark, "Slider", [900.0, 600.0]),
        (
            "49i-pictures-actual-difference",
            Light,
            "Difference",
            [900.0, 600.0],
        ),
        (
            "49i-pictures-actual-shortest",
            Dark,
            "Side by side",
            [450.0, 300.0],
        ),
    ] {
        shot_at(dir, name, plans(theme), size, |h| {
            for label in [way, "Actual size"] {
                h.get_by_label(label).click_accesskit();
                h.run_ok();
            }
        });
    }
    // One alone, as large as there is room for, and as it shows until the
    // other copy is there.
    let one = |waiting| {
        let mut one = Shown::build(Some(Ok(part(&plan()))), None);
        one.waiting = waiting;
        viewing(Dark, "docs/plan.png", one)
    };
    shot(dir, "49d-picture", one(false), |_| {});
    shot(dir, "49d-picture-waiting", one(true), |_| {});
    // The same while the other copy is read as a wide window shows two.
    for (name, theme, size) in [
        ("49d-picture-waiting-small", Light, [900.0, 600.0]),
        ("49d-picture-waiting-shortest", Dark, [450.0, 300.0]),
    ] {
        let f = one(true);
        f.update(|s| s.me.theme = theme);
        shot_at(dir, name, f, size, |_| {});
    }
    // One whose file ends too soon, beside the whole of it.
    let short = both(&plan(), &plan_cut_short());
    let f = viewing(Dark, "docs/plan.jpg", short);
    shot(dir, "49j-picture-cut-short", f, |_| {});
    // One of which not all is kept says so at its own size.
    let long = Shown::build(Some(Ok(part(&page()))), None);
    let f = viewing(Light, "docs/sign-in-page.png", long);
    shot(dir, "49k-picture-long", f, |h| {
        // As a graphics card has it.
        h.input_mut().max_texture_side = Some(8_192);
        h.get_by_label("Actual size").click_accesskit();
        h.run_ok();
    });
    // Two sizes, lined up by what they share.
    let longer = both(&plan(), &plan_longer());
    let f = viewing(Dark, "docs/plan.png", longer);
    shot(dir, "49e-pictures-longer", f, |_| {});
    // Small ones that can be seen through.
    let icons = |here, there| both(&icon(here, [214, 92, 120]), &icon(there, [120, 110, 220]));
    let f = viewing(Light, "icons/flower.png", icons(32, 32));
    shot(dir, "49f-pictures-tiny", f, |_| {});
    let f = viewing(Dark, "icons/flower.png", icons(256, 512));
    shot(dir, "49f-pictures-see-through", f, |_| {});
    // Two that move, and start alike.
    let two = both(&moving([120, 110, 220]), &moving([232, 160, 60]));
    let f = viewing(Dark, "icons/flower.gif", two);
    shot(dir, "49f-pictures-moving", f, |_| {});
    // Videos, of which a still shows, and one of which none does.
    let videos = |there: Option<&[u8]>| {
        let ok = |got: Got| Some(Ok(got));
        let there = ok(video(there, 12_900_000));
        Shown::of(ok(video(Some(&plan()), 12_400_000)), there)
    };
    let f = viewing(Dark, "docs/tour.mp4", videos(Some(&plan_there())));
    shot(dir, "49g-videos", f, |_| {});
    let f = viewing(Light, "docs/tour.mp4", videos(None));
    shot(dir, "49g-video-without-a-still", f, |_| {});
    let zip = Shown::build(Some(Ok(part(b"PK\x03\x04\0\0"))), None);
    shot(
        dir,
        "49h-no-picture",
        viewing(Dark, "seeds.zip", zip),
        |_| {},
    );
}
