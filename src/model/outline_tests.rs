use super::*;

#[derive(Clone, Debug, PartialEq)]
struct G(String, usize);

fn g(name: &str, depth: usize) -> G {
    G(name.into(), depth)
}

impl Nested for G {
    fn name(&self) -> &str {
        &self.0
    }
    fn set_name(&mut self, name: String) {
        self.0 = name;
    }
    fn depth(&self) -> usize {
        self.1
    }
    fn set_depth(&mut self, depth: usize) {
        self.1 = depth;
    }
}

/// a { b { c }, d }, e { f }, g
fn some() -> Vec<G> {
    [
        ("a", 0),
        ("b", 1),
        ("c", 2),
        ("d", 1),
        ("e", 0),
        ("f", 1),
        ("g", 0),
    ]
    .map(|(name, depth)| g(name, depth))
    .to_vec()
}

/// Each name after as many dots as it is deep.
fn read(all: &[G]) -> String {
    let each = all.iter().map(|g| format!("{}{}", ".".repeat(g.1), g.0));
    each.collect::<Vec<_>>().join(" ")
}

fn at(all: &[G], name: &str) -> usize {
    all.iter().position(|g| g.0 == name).expect("it is there")
}

#[test]
fn each_is_in_the_nearest_one_before_it_that_is_less_deep() {
    let all = some();
    assert_eq!(children(&all, None), [0, 4, 6]);
    assert_eq!(children(&all, Some(0)), [1, 3]);
    assert_eq!(children(&all, Some(6)), [0; 0]);
    let up: Vec<_> = (0..all.len()).map(|i| parent(&all, i)).collect();
    assert_eq!(up, [None, Some(0), Some(1), Some(0), None, Some(4), None]);
    assert_eq!(full_name(&all, 2), "a > b > c");
    assert_eq!(full_name(&all, 6), "g");
    assert_eq!((end(&all, 0), end(&all, 1), end(&all, 6)), (4, 3, 7));
}

/// Wherever it goes, what is in it comes along, on its levels.
#[test]
fn one_goes_into_another_with_all_that_is_in_it() {
    for (name, to, then, place) in [
        ("b", Some("e"), "a .d e .f .b ..c g", 4),
        ("b", None, "a .d e .f g b .c", 5),
        ("e", Some("d"), "a .b ..c .d ..e ...f g", 4),
        ("g", Some("c"), "a .b ..c ...g .d e .f", 3),
        // Into the one it is in already: last there.
        ("b", Some("a"), "a .d .b ..c e .f g", 2),
    ] {
        let mut all = some();
        let i = at(&all, name);
        let to = to.map(|to| at(&all, to));
        assert_eq!(put(&mut all, i, to), Some(place), "{name}");
        assert_eq!(read(&all), then, "{name}");
        assert_eq!(all[place].0, name);
    }
}

#[test]
fn one_fits_neither_into_itself_nor_past_the_last_level() {
    let mut all = some();
    for to in ["a", "b", "c", "d"] {
        let to = at(&all, to);
        assert_eq!(put(&mut all, 0, Some(to)), None);
    }
    assert_eq!(all, some());
    // Five levels of its own go into nothing.
    let mut deep: Vec<_> = (0..LEVELS).map(|n| g("x", n)).collect();
    deep.push(g("y", 0));
    assert!(!fits(&deep, 0, Some(LEVELS)));
    assert!(!fits(&deep, LEVELS, Some(LEVELS - 1)));
    assert!(fits(&deep, LEVELS, Some(LEVELS - 2)));
    assert!(fits(&deep, 0, None));
}

#[test]
fn one_moves_among_the_ones_beside_it_alone() {
    for (name, n, then) in [
        ("a", 1, "e .f a .b ..c .d g"),
        ("a", 2, "e .f g a .b ..c .d"),
        ("a", 9, "e .f g a .b ..c .d"),
        ("g", 0, "g a .b ..c .d e .f"),
        ("d", 0, "a .d .b ..c e .f g"),
        ("b", 1, "a .d .b ..c e .f g"),
        ("f", 5, "a .b ..c .d e .f g"),
    ] {
        let mut all = some();
        let i = at(&all, name);
        let now = reorder(&mut all, i, n);
        assert_eq!(read(&all), then, "{name} to {n}");
        assert_eq!(all[now].0, name);
    }
}

#[test]
fn what_was_in_one_that_goes_takes_its_place() {
    for (name, then) in [
        ("a", "b .c d e .f g"),
        ("b", "a .c .d e .f g"),
        ("g", "a .b ..c .d e .f"),
    ] {
        let mut all = some();
        let i = at(&all, name);
        assert_eq!(remove(&mut all, i).0, name);
        assert_eq!(read(&all), then, "{name}");
    }
}

/// Two in one place that read the same would be one to whoever names them.
#[test]
fn what_comes_beside_one_of_its_name_gets_a_number() {
    let long = "n".repeat(60);
    let mut all = vec![
        g("a", 0),
        g("Work", 1),
        g("in it", 2),
        g("work 2", 1),
        g(&long, 1),
        g("free", 1),
        g("work", 0),
        g(&long, 0),
    ];
    remove(&mut all, 0);
    let cut = format!("{} 2", "n".repeat(55));
    let then = format!("Work 3 .in it work 2 {cut} free work {long}");
    assert_eq!(read(&all), then);
}

/// A version from before saves all groups beside each other, and with them
/// two of one name that were in different ones.
#[test]
fn a_list_from_a_file_has_no_two_of_a_name_in_one_place() {
    let mut all = vec![
        g("Build", 0),
        g("Release", 0),
        g("Deploy", 0),
        g("release", 0),
        g("Release 2", 0),
        g("Release", 1),
        g("RELEASE", 1),
    ];
    mend(&mut all);
    let then = "Build Release Deploy release 3 Release 2 .Release .RELEASE 2";
    assert_eq!(read(&all), then);
    let mut fine = some();
    mend(&mut fine);
    assert_eq!(fine, some());
    // They would look the same in the list.
    let mut accents = vec![g("\u{c9}t\u{e9}", 0), g("e\u{301}te\u{301}", 0)];
    mend(&mut accents);
    assert_eq!(accents[1].name(), "e\u{301}te\u{301} 2");
}

/// As a file may say anything.
#[test]
fn a_level_that_nothing_leads_to_is_made_one_that_something_does() {
    let mut all: Vec<_> = [3, 5, 1, 9, 9, 9, 9, 9, 0].map(|n| g("x", n)).to_vec();
    settle(&mut all);
    let depths: Vec<_> = all.iter().map(|g| g.1).collect();
    assert_eq!(depths, [0, 1, 1, 2, 3, 4, 4, 4, 0]);
    let mut fine = some();
    settle(&mut fine);
    assert_eq!(fine, some());
}
