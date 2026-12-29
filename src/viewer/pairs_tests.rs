use super::*;
use std::time::Duration;

fn paired(old: &[&str], new: &[&str]) -> Vec<(usize, usize)> {
    let by = Instant::now() + Duration::from_secs(5);
    pairs(old, new, &mut Words::default(), by)
}

/// A long list of numbers can come to seconds, whether in one block or many.
#[test]
fn past_its_time_it_pairs_no_more() {
    let old: Vec<String> = (0..9_000).map(|n| format!("{}", n * 7 % 100)).collect();
    let new: Vec<String> = (0..8_000).map(|n| format!("{}", n * 3 % 101)).collect();
    let [old, new] = [&old, &new].map(|all| all.iter().map(String::as_str).collect::<Vec<_>>());
    for n in [1_000, 8_000] {
        let start = Instant::now();
        let by = start + Duration::from_millis(1);
        for _ in 0..50 {
            pairs(&old[..n + 1], &new[..n], &mut Words::default(), by);
        }
        let took = start.elapsed();
        assert!(took < Duration::from_millis(800), "{n}: {took:?}");
    }
}

#[test]
fn a_line_faces_the_one_it_shares_the_most_with() {
    let old = ["water: evening", "beds: 4 by the shed", "tools: spade"];
    let new = [
        "# What to do",
        "water: morning",
        "beds: 6 by the shed",
        "seeds: none",
    ];
    // The last ones share too little to be the same line.
    assert_eq!(paired(&old, &new), [(0, 1), (1, 2)]);
    // They never cross, whatever moved.
    let new = ["beds: 6 by the shed", "water: morning"];
    assert_eq!(paired(&old, &new), [(1, 0)]);
}

#[test]
fn lines_without_words_go_by_their_signs() {
    assert_eq!(paired(&["});", "x"], &["y", "});"]), [(0, 1)]);
    assert!(paired(&["", "a"], &["", "b", "c"]).is_empty());
}

/// Comparing each with each would take seconds.
#[test]
fn a_long_block_is_lined_up_by_how_its_lines_start() {
    let line = |n: usize, m: usize| format!("bed{n}: {m} plants, watered every evening in summer");
    let old: Vec<String> = (0..2_000).map(|n| line(n, 4)).collect();
    let new: Vec<String> = (0..2_000).map(|n| line(n, 5)).collect();
    let mut new: Vec<&str> = new.iter().map(String::as_str).collect();
    let old: Vec<&str> = old.iter().map(String::as_str).collect();
    assert!(
        paired(&old, &new)
            .into_iter()
            .eq((0..2_000).map(|i| (i, i)))
    );
    new.insert(700, "beans: none");
    let pairs = paired(&old, &new);
    assert_eq!(
        (pairs[699], pairs[700], pairs.len()),
        ((699, 699), (700, 701), 2_000)
    );
}
