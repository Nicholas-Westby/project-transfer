use super::*;
use egui::{pos2, vec2};

/// Cards 10 by 10 on a grid of `columns`, `count` of them.
fn grid(columns: usize, count: usize) -> Vec<(Id, Rect)> {
    let at = |i: usize| pos2((i % columns) as f32 * 12.0, (i / columns) as f32 * 12.0);
    let card = |i| (Id::unique(i), Rect::from_min_size(at(i), vec2(10.0, 10.0)));
    (0..count).map(card).collect()
}

#[test]
fn a_grid_is_read_into_its_rows() {
    let cards = grid(5, 14);
    let rows = rows(&cards);
    let lengths: Vec<usize> = rows.iter().map(Vec::len).collect();
    assert_eq!(lengths, [5, 5, 4]);
}

#[test]
fn the_arrows_move_across_and_down_the_grid_and_stop_at_its_edges() {
    let cards = grid(5, 14);
    let rows = rows(&cards);
    let to = |at: usize, key: Key| step(&cards, &rows, at, key);
    assert_eq!(to(0, Key::ArrowRight), 1);
    assert_eq!(to(6, Key::ArrowLeft), 5);
    assert_eq!(to(1, Key::ArrowDown), 6);
    assert_eq!(to(6, Key::ArrowUp), 1);
    // The edges: the first row's top, the last row's bottom, each row's
    // ends.
    for at in 0..5 {
        assert_eq!(to(at, Key::ArrowUp), at);
    }
    for at in 10..14 {
        assert_eq!(to(at, Key::ArrowDown), at);
    }
    for at in [0, 5, 10] {
        assert_eq!(to(at, Key::ArrowLeft), at);
    }
    for at in [4, 9, 13] {
        assert_eq!(to(at, Key::ArrowRight), at);
    }
    // Above a gap in a shorter last row: its nearest card.
    assert_eq!(to(9, Key::ArrowDown), 13);
}

#[test]
fn a_column_is_a_row_each() {
    let items: Vec<(Id, Rect)> = (0..3)
        .map(|i| {
            let top = i as f32 * 20.0;
            (
                Id::unique(i),
                Rect::from_min_size(pos2(0.0, top), vec2(80.0, 18.0)),
            )
        })
        .collect();
    let rows = rows(&items);
    let to = |at: usize, key: Key| step(&items, &rows, at, key);
    assert_eq!(to(0, Key::ArrowDown), 1);
    assert_eq!(to(2, Key::ArrowUp), 1);
    assert_eq!(to(0, Key::ArrowUp), 0);
    assert_eq!(to(2, Key::ArrowDown), 2);
    assert_eq!(to(1, Key::ArrowLeft), 1);
    assert_eq!(to(1, Key::ArrowRight), 1);
}
