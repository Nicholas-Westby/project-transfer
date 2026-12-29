use super::*;
use crate::net::FilePart;
use crate::ui::file_notes::text_of;
use crate::viewer::Shown;

/// Two copies as the core hands them to the window.
pub fn shown(here: &str, there: &str) -> Shown {
    let part = |t: &str| {
        Some(Ok(FilePart {
            size: t.len() as u64,
            mtime_ms: 0,
            bytes: t.as_bytes().to_vec(),
        }))
    };
    Shown::build(part(here), part(there))
}

pub fn lines(shown: &Shown) -> Lines<'_> {
    let copies = [&shown.here, &shown.there];
    Lines {
        texts: copies.map(|c| c.as_ref().and_then(text_of).expect("a text")),
        rows: &shown.rows,
        within: &shown.within,
        differences: &shown.differences,
    }
}

/// `lines` in rows of `wide` characters.
fn wrapped(lines: &Lines<'_>, wide: usize, open: &[Key]) -> Layout {
    let open = open.iter().copied().collect();
    with_pen(wide, |pen| Layout::wrapped(lines, pen, &open))
}

/// `lines`, each on one row.
fn whole(lines: &Lines<'_>) -> Layout {
    with_pen(0, |pen| Layout::whole(lines, pen))
}

fn with_pen(wide: usize, write: impl FnOnce(&mut Pen<'_>) -> Layout) -> Layout {
    write(&mut Pen {
        wide: wide as f32,
        plain: 1.0,
        sign: &mut |_| 1.0,
    })
}

/// The rows of `layout` as they show: `~` where they differ, what each copy
/// has, and `=` with the number of characters for a stretch that is folded.
fn rows(lines: &Lines<'_>, layout: &Layout) -> Vec<String> {
    let row = |p: &Piece| {
        if let Some(fold) = p.fold {
            let sign = if fold.open { "-" } else { "=" };
            return format!("{sign} {}", fold.characters);
        }
        let pair = lines.pair(p.pair);
        let side = |i: usize| match p.has[i] {
            true => &pair[i][p.at[i].clone()],
            false => ".",
        };
        let sign = if p.differs { "~" } else { " " };
        format!("{sign}{}|{}", side(0), side(1))
    };
    layout.pieces.iter().map(row).collect()
}

#[test]
fn a_line_has_one_row_or_as_many_as_it_needs() {
    let two = shown(
        "one\n\ntwo three four\nfive\n",
        "one\n\ntwo 3 four\nsix\nseven\n",
    );
    let lines = lines(&two);
    let whole = whole(&lines);
    let last = ["~five|six", "~.|seven"];
    assert_eq!(
        rows(&lines, &whole),
        [&[" one|one", " |", "~two three four|two 3 four"], &last[..]].concat()
    );
    assert_eq!(whole.runs, [Range { start: 2, end: 5 }]);
    let narrow = wrapped(&lines, 10, &[]);
    assert_eq!(
        rows(&lines, &narrow),
        [
            &[" one|one", " |", "~two three |two 3 ", " four|four"],
            &last[..]
        ]
        .concat()
    );
    // It starts and ends where something differs.
    assert_eq!(narrow.runs, [Range { start: 2, end: 6 }]);
    assert!(narrow.is_long(2) && !narrow.is_long(0));
}

/// A long line of numbered words, of which `changed` are others in the copy
/// there.
fn long(words: usize, changed: &[usize]) -> Shown {
    let word = |n: usize| format!("w{n:03}");
    let there = |n: usize| match changed.contains(&n) {
        true => format!("X{n:03}"),
        false => word(n),
    };
    let line = |word: &dyn Fn(usize) -> String| (0..words).map(word).collect::<Vec<_>>().join(" ");
    shown(&line(&word), &line(&there))
}

#[test]
fn what_is_far_from_any_change_of_a_long_line_is_folded() {
    let two = long(100, &[50]);
    let lines = lines(&two);
    let layout = wrapped(&lines, 20, &[]);
    // Four words to a row, of which the one that differs is on the 13th.
    assert_eq!(
        rows(&lines, &layout),
        [
            " w000 w001 w002 w003 |w000 w001 w002 w003 ",
            "= 180",
            " w040 w041 w042 w043 |w040 w041 w042 w043 ",
            " w044 w045 w046 w047 |w044 w045 w046 w047 ",
            "~w048 w049 w050 w051 |w048 w049 X050 w051 ",
            " w052 w053 w054 w055 |w052 w053 w054 w055 ",
            " w056 w057 w058 w059 |w056 w057 w058 w059 ",
            "= 199",
        ]
    );
    assert_eq!(layout.runs, [Range { start: 4, end: 5 }]);
    // Each opens by itself, however wide the copies are, and can be shut.
    for (key, first, count) in [((0, 0), 1, 180), ((0, 1), 7, 199)] {
        let open = wrapped(&lines, 20, &[key]);
        let all = rows(&lines, &open);
        assert_eq!(all[first], format!("- {count}"));
        assert!(all[first + 1].starts_with(" w"), "{all:?}");
        assert!(all.len() > 15, "{all:?}");
        let wider = wrapped(&lines, 25, &[key]);
        let shut = |l: &Layout| {
            let folds = l.pieces.iter().filter_map(|p| p.fold);
            folds.filter(|f| !f.open).count()
        };
        assert_eq!((shut(&open), shut(&wider)), (1, 1));
    }
}

#[test]
fn little_that_is_the_same_is_not_folded_and_nothing_of_one_copy_alone() {
    let folds = |l: &Layout| l.pieces.iter().filter(|p| p.fold.is_some()).count();
    // Eight rows between two changes, less two after the one and before the
    // other: too few to be worth a click.
    let near = long(60, &[8, 43]);
    assert_eq!(folds(&wrapped(&lines(&near), 20, &[])), 0);
    // Lines that are the same are there to be read, up to a point.
    let same = long(150, &[]);
    assert_eq!(folds(&wrapped(&lines(&same), 20, &[])), 0);
    let longer = long(200, &[]);
    assert_eq!(folds(&wrapped(&lines(&longer), 20, &[])), 1);
    let one = shown("same\n", &format!("same\n{}", "all new ".repeat(100)));
    let one = wrapped(&lines(&one), 20, &[]);
    assert_eq!((folds(&one), one.pieces.len()), (0, 41));
}

#[test]
fn each_change_far_from_the_others_in_a_line_has_its_own_rows() {
    let two = long(100, &[2, 50, 51, 99]);
    let lines = lines(&two);
    let whole = whole(&lines);
    assert_eq!(whole.runs, vec![0..1; 3]);
    let layout = wrapped(&lines, 20, &[]);
    let all = rows(&lines, &layout);
    let of = |run: &Range<usize>| all[run.clone()].join("");
    let [first, second, third] = &layout.runs[..] else {
        panic!("{:?}", layout.runs)
    };
    assert_eq!(of(first), "~w000 w001 w002 w003 |w000 w001 X002 w003 ");
    assert_eq!(of(second), "~w048 w049 w050 w051 |w048 w049 X050 X051 ");
    assert_eq!(of(third), "~w096 w097 w098 w099|w096 w097 w098 X099");
}

/// Which it is told by when the copies get another width.
#[test]
fn a_place_in_a_line_is_found_again_in_other_rows() {
    let two = long(100, &[50]);
    let lines = lines(&two);
    for wide in [20, 33, 48] {
        let layout = wrapped(&lines, wide, &[(0, 0), (0, 1)]);
        for (n, piece) in layout.pieces.iter().enumerate() {
            // The row over a stretch and the first one of it start alike.
            let row = layout.row_of(piece.pair, piece.at.clone().map(|r| r.start));
            assert_eq!(row, n + usize::from(piece.fold.is_some()), "{wide}");
        }
        let middle = layout.row_of(0, [252, 252]);
        assert!(layout.pieces[middle].at[0].contains(&252), "{wide}");
    }
}
