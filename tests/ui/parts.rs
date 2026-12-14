//! A part of a window drawn alone (`parts::grab_near`), as the checks of
//! what is drawn read it, has the pixels it has in a picture of the whole
//! window: in looks that draw patterns too, at an edge, and cut off where
//! it runs out of the window.

use crate::ui_support::parts::grab_near;
use crate::ui_support::pixels::{grab, same};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build};
use egui::{Rect, pos2, vec2};
use project_transfer::model::ThemeChoice;

#[test]
fn a_part_drawn_alone_is_as_it_is_in_the_whole_window() {
    let fake = FakeBackend::seeded();
    let mut h = build(fake.clone(), Box::new(NoPicker), SIZE, 2.0, true);
    h.run_ok();
    // A row, a control at the window's edge, a part between pixels and
    // one that runs out of the window.
    let parts = [
        Rect::from_min_size(pos2(10.3, 60.7), vec2(240.0, 90.5)),
        Rect::from_min_size(pos2(0.0, 0.0), vec2(120.0, 40.0)),
        Rect::from_min_size(pos2(500.25, 300.75), vec2(77.5, 33.3)),
        Rect::from_min_size(pos2(1040.0, 680.0), vec2(200.0, 200.0)),
    ];
    for theme in ThemeChoice::ALL {
        fake.update(|s| s.me.theme = theme);
        h.run_ok();
        let whole = grab(&mut h);
        for part in parts {
            let alone = grab_near(&mut h, part);
            assert_eq!(same(&whole, &alone), Ok(()), "{theme:?}, {part:?}");
        }
    }
}
