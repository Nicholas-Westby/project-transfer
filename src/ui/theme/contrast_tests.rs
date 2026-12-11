use super::*;
use crate::ui::theme::{hex, states};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn contrast_runs_from_one_to_twenty_one_either_way_round() {
    assert!(close(ratio(Color32::BLACK, Color32::WHITE), 21.0));
    assert!(close(ratio(Color32::WHITE, Color32::BLACK), 21.0));
    assert!(close(ratio(hex(0x777777), hex(0x777777)), 1.0));
}

#[test]
fn contrast_matches_known_pairs() {
    // The grey that just passes AA on white, and one that just fails.
    assert!(close(ratio(hex(0x767676), Color32::WHITE), 4.54));
    assert!(ratio(hex(0x777777), Color32::WHITE) < TEXT);
    // Pure primaries on black.
    assert!(close(ratio(hex(0xFF0000), Color32::BLACK), 5.25));
    assert!(close(ratio(hex(0x0000FF), Color32::BLACK), 2.44));
}

#[test]
fn a_translucent_colour_counts_as_it_shows() {
    let dim = Color32::from_black_alpha(128);
    let seen = over(dim, Color32::WHITE);
    assert!((126..=128).contains(&seen.r()), "{seen:?}");
    assert_eq!(over(Color32::TRANSPARENT, hex(0x123456)), hex(0x123456));
    assert_eq!(over(Color32::RED, Color32::BLUE), Color32::RED);
}

#[test]
fn moving_toward_stops_as_soon_as_every_ground_is_met() {
    let grounds = [hex(0x161A1F), hex(0x1F242B)];
    let c = toward(hex(0x1F242B), hex(0xE3E8EE), 0.0, TEXT, &grounds);
    assert!(grounds.iter().all(|g| ratio(c, *g) >= TEXT));
    // A step less would not do.
    let before = toward(hex(0x1F242B), hex(0xE3E8EE), 0.0, TEXT - 0.2, &grounds);
    assert!(luminance(before) < luminance(c));
}

#[test]
fn a_fill_gives_way_to_the_text_on_it() {
    let (white, ink) = (Color32::WHITE, hex(0x1C232B));
    // Grey text that passes on white: the fill can darken only a little.
    let grey = hex(0x6A6A6A);
    let f = fill(white, ink, 0.5, &[grey]);
    assert!(ratio(grey, f) >= TEXT);
    assert!(f != white && luminance(f) > luminance(mix(white, ink, 0.5)));
    // Nothing on it: it goes the whole way.
    assert_eq!(fill(white, ink, 0.3, &[]), mix(white, ink, 0.3));
}

#[test]
fn a_filled_buttons_states_go_from_its_text_where_there_is_room() {
    let dark = hex(0x161A1F);
    for paint in [
        Paint {
            fill: hex(0x6FA8E6),
            text: dark,
        },
        Paint {
            fill: hex(0x2A63A0),
            text: Color32::WHITE,
        },
        Paint {
            fill: hex(0xFF8FBF),
            text: hex(0x15151B),
        },
    ] {
        let rest = ratio(paint.text, paint.fill);
        for state in states::of(paint) {
            assert!(ratio(paint.text, state) > rest, "{paint:?}: {state:?}");
        }
    }
    // White can go no lighter: it darkens, its text still at 4.5:1.
    let white = Paint {
        fill: Color32::WHITE,
        text: dark,
    };
    for state in states::of(white) {
        assert!(state != Color32::WHITE && ratio(dark, state) >= TEXT);
    }
}
