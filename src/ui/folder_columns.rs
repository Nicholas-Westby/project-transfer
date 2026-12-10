//! The widths of the folders table's columns: each keeps what it needs
//! while the table fits, and the widest give way first when it doesn't.

use egui::{TextWrapMode, Ui};

/// The gap between columns, the "More" button that ends each row, and the
/// narrowest a column gets.
pub(super) const GAP: f32 = 28.0;
pub(super) const MORE: f32 = 28.0;
pub(super) const MIN_COL: f32 = 80.0;

/// The widest of a column's texts, and never under the narrowest column.
pub(super) fn widest(head: f32, rest: impl Iterator<Item = f32>) -> f32 {
    rest.fold(head.max(MIN_COL), f32::max)
}

/// A cell as wide as its column; text that doesn't fit ends in "…" and
/// shows in full on hover.
pub(super) fn cell<R>(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.set_width(width);
        ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
        add(ui)
    })
    .inner
}

/// The widths of the columns before "More". Each keeps what it needs while
/// the table fits; otherwise the widest give way first, down to one width
/// they share, so short columns keep theirs.
pub(super) fn column_widths<const N: usize>(available: f32, natural: [f32; N]) -> [f32; N] {
    let n = N as f32;
    let room = (available - MORE - n * GAP).max(n * MIN_COL);
    if natural.iter().sum::<f32>() <= room {
        return natural;
    }
    let mut narrowest_first = natural;
    narrowest_first.sort_by(f32::total_cmp);
    let mut left = room;
    let mut cap = f32::INFINITY;
    for (i, width) in narrowest_first.into_iter().enumerate() {
        let share = left / (N - i) as f32;
        if width > share {
            cap = share;
            break;
        }
        left -= width;
    }
    natural.map(|w| w.min(cap))
}

#[cfg(test)]
mod tests {
    use super::column_widths;

    #[test]
    fn the_widest_columns_give_way_only_when_the_table_does_not_fit() {
        // The "More" button and three gaps take 112 points.
        let cases = [
            // Everything fits: each column keeps what it needs.
            (800.0, [100.0, 300.0, 200.0], [100.0, 300.0, 200.0]),
            // The short columns keep their width; the long one gets the rest.
            (590.0, [100.0, 320.0, 120.0], [100.0, 258.0, 120.0]),
            (590.0, [100.0, 120.0, 320.0], [100.0, 120.0, 258.0]),
            (590.0, [400.0, 100.0, 120.0], [258.0, 100.0, 120.0]),
            // Two long ones share what the short one leaves.
            (590.0, [100.0, 320.0, 300.0], [100.0, 189.0, 189.0]),
            // All long: they share alike.
            (592.0, [420.0, 320.0, 218.0], [160.0, 160.0, 160.0]),
            // Never narrower than the smallest column.
            (300.0, [100.0, 320.0, 300.0], [80.0, 80.0, 80.0]),
        ];
        for (available, natural, want) in cases {
            assert_eq!(
                column_widths(available, natural),
                want,
                "{available} {natural:?}"
            );
        }
    }
}
