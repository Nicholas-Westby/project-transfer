use super::*;

/// What passed every check before: each shows nothing, or a blank, and
/// none of them is a format character.
const BLANK: [char; 13] = [
    '\u{3164}',  // Hangul filler
    '\u{115F}',  // Hangul choseong filler
    '\u{1160}',  // Hangul jungseong filler
    '\u{FFA0}',  // halfwidth Hangul filler
    '\u{2800}',  // braille pattern blank
    '\u{034F}',  // combining grapheme joiner
    '\u{FE0F}',  // variation selector 16
    '\u{E0100}', // variation selector 17
    '\u{180B}',  // Mongolian free variation selector
    '\u{17B4}',  // Khmer inherent vowel
    '\u{E000}',  // private use
    '\u{FFFC}',  // object replacement
    '\u{0378}',  // nothing assigned
];

#[test]
fn characters_that_show_nothing_are_told() {
    for c in BLANK {
        assert!(shows_nothing(c), "U+{:04X}", u32::from(c));
    }
    let format = [
        '\u{202E}',
        '\u{2066}',
        '\u{200B}',
        '\u{200C}',
        '\u{200D}',
        '\u{FEFF}',
        '\u{E0041}',
        '\u{AD}',
        '\u{61C}',
        '\u{2060}',
    ];
    for c in format {
        assert!(shows_nothing(c), "U+{:04X}", u32::from(c));
    }
    // Noncharacters, and private use beyond the first plane.
    for c in ['\u{FDD0}', '\u{FFFF}', '\u{F0000}', '\u{10FFFD}'] {
        assert!(shows_nothing(c), "U+{:04X}", u32::from(c));
    }
    // An accent shows on what it follows.
    for c in ['a', 'é', '\u{0435}', '日', '👍', ' ', '-', '\u{0301}', '\t'] {
        assert!(!shows_nothing(c), "U+{:04X}", u32::from(c));
    }
}

#[test]
fn spaces_other_than_the_plain_one_are_told() {
    for c in [
        '\u{A0}', '\u{2007}', '\u{3000}', '\u{2003}', '\u{202F}', '\u{205F}', '\u{1680}',
    ] {
        assert!(odd_space(c), "U+{:04X}", u32::from(c));
        assert!(hides(c), "U+{:04X}", u32::from(c));
    }
    assert!(!odd_space(' '));
    assert!(!odd_space('\t'));
    assert!(!hides(' '));
}

#[test]
fn names_that_look_alike_are_told() {
    assert!(alike("Deploy", "deploy"));
    assert!(alike(" Deploy ", "Deploy"));
    // Cyrillic е, and Cyrillic Т, о and р.
    assert!(alike("Deploy", "D\u{0435}ploy"));
    assert!(alike("Top", "\u{0422}\u{043E}\u{0440}"));
    // What shows nothing doesn't tell two names apart.
    assert!(alike("Deploy", "De\u{200D}ploy"));
    assert!(alike("Deploy", "Deploy\u{034F}"));
    // Nor do letters drawn alike, such as a capital I and a small l; a
    // small i has its dot.
    assert!(alike("Install", "lnstall"));
    assert!(!alike("install", "lnstall"));
    assert!(!alike("Deploy", "Deploy now"));
    assert!(!alike("Lint", "Test"));
    assert!(!alike("Build 1", "Build 2"));
}

/// Names that differ only in a run of spaces, in case as Unicode folds it,
/// in an accent or in small capitals read alike too, as do fullwidth
/// letters and ligatures.
#[test]
fn names_alike_but_for_spaces_case_accents_or_small_capitals_are_told() {
    for (a, b) in [
        ("Deploy  app", "deploy app"),
        (" Pull   files ", "Pull files"),
        ("L\u{130}NT", "Lint"),
        ("l\u{131}nt", "Lint"),
        // ᴅᴇᴘʟᴏʏ, in small capitals.
        ("\u{1D05}\u{1D07}\u{1D18}\u{29F}\u{1D0F}\u{28F}", "Deploy"),
        ("Deploy\u{323}", "Deploy"),
        ("Deploy\u{332}", "Deploy"),
        ("De\u{301}ploy", "Déploy"),
        ("\u{FF24}\u{FF45}\u{FF50}\u{FF4C}\u{FF4F}\u{FF59}", "Deploy"),
        ("STRASSE", "Stra\u{DF}e"),
        ("\u{FB01}x", "fix"),
    ] {
        assert!(alike(a, b), "{a:?} and {b:?}");
    }
    // A space between words still tells names apart, as do other letters.
    assert!(!alike("Deploy app", "Deployapp"));
    assert!(!alike("Lint", "Link"));
    assert!(!alike("Build 1", "Build 2"));
}

#[test]
fn marks_stacked_on_one_character_are_counted() {
    assert_eq!(stacked("Caf\u{E9}"), None);
    assert_eq!(stacked("Cafe\u{301}"), None);
    // Vietnamese ệ as a letter and two marks.
    assert_eq!(stacked("Vie\u{323}\u{302}t"), None);
    assert_eq!(stacked("a\u{301}\u{302}\u{303}"), Some(3));
    let zalgo = format!("Deploy{}", "\u{301}\u{346}".repeat(40));
    assert_eq!(stacked(&zalgo), Some(80));
    // What shows nothing is no mark here: it is refused or coded anyway.
    assert_eq!(stacked("a\u{FE0F}\u{FE0F}\u{FE0F}"), None);
    assert!(is_mark('\u{301}') && is_mark('\u{20DD}'));
    assert!(!is_mark('\u{FE0F}') && !is_mark('a'));
}

/// What a shell reads as something else than it looks: quotes, dashes and
/// signs outside ASCII, and letters drawn like ASCII ones. Letters with no
/// ASCII look-alike, and pictures, are what they look like.
#[test]
fn what_could_pass_for_ascii_in_a_command_is_told() {
    for c in [
        '\u{201D}',
        '\u{201C}',
        '\u{2018}',
        '\u{2019}',
        '\u{FF04}',
        '\u{2010}',
        '\u{2013}',
        '\u{2014}',
        '\u{27E8}',
        '\u{3008}',
        '\u{AB}',
        '\u{430}',
        '\u{3BF}',
        '\u{37E}',
        '\u{FF5C}',
        '\u{FF1B}',
        '\u{131}',
        '\u{2044}',
        '\u{FF21}',
        '\u{1D41A}',
    ] {
        assert!(mimics(c), "U+{:04X}", u32::from(c));
    }
    for c in [
        'a',
        '"',
        ';',
        '|',
        '\u{E9}',
        '\u{FC}',
        '\u{F1}',
        '\u{436}',
        '\u{65E5}',
        '\u{1F680}',
        '\u{2713}',
        '\u{A9}',
        '\u{301}',
    ] {
        assert!(!mimics(c), "U+{:04X}", u32::from(c));
    }
}

#[test]
fn a_text_with_nothing_to_read_in_it_is_blank() {
    for text in [
        "",
        " ",
        "\t\r\n",
        "\u{A0}\u{3000}\u{2028}",
        "\u{200B}\u{FEFF}\u{E0041}",
        "\u{3164}\u{2800}",
        "\0\u{1B}",
        // What sets a note apart from its text, and hieroglyphs in place.
        "\u{FFF9}\u{FFFA}\u{FFFB}",
        "\u{13430}\u{13438}\u{1343F}",
        // Fillers of two scripts.
        "\u{16FE4}",
        "\u{13441}\u{13442}",
        // Unicode never gives these a meaning.
        "\u{FDD0}\u{FDEF}\u{FFFE}\u{FFFF}\u{1FFFE}\u{10FFFF}",
    ] {
        assert!(blank(text), "{text:?}");
    }
    assert!(!shows("\u{16FE4}\u{13441}\u{13442}"));
    // The last three show where a font has them, or on what they follow.
    for text in ["a", " . ", "\u{200D}é", "\u{F8FF}", "\u{0378}", "\u{0301}"] {
        assert!(!blank(text), "{text:?}");
    }
    // Drawn, one to stand for half a blank and one around a number.
    for text in ["\u{303F}", "\u{0600}"] {
        assert!(!blank(text), "{text:?}");
    }
}

#[test]
fn a_character_is_taken_for_the_plain_one_it_reads_as() {
    for (c, plain) in [
        ('１', '1'),
        ('．', '.'),
        ('。', '.'),
        ('｡', '.'),
        ('＠', '@'),
        ('ｅ', 'e'),
        // Digits of other scripts, and of a row that has others beside it.
        ('٠', '0'),
        ('٥', '5'),
        ('९', '9'),
        ('\u{1D7D7}', '9'),
        ('\u{1D7FF}', '9'),
        ('–', '-'),
        ('—', '-'),
        ('\u{2212}', '-'),
        ('\u{435}', 'e'),
        ('\u{410}', 'A'),
    ] {
        assert_eq!(taken_for(c), Some(plain), "U+{:04X}", u32::from(c));
    }
    for c in ['1', '.', 'é', '年', '½', '✓', '\u{200B}', '\u{A0}'] {
        assert_eq!(taken_for(c), None, "U+{:04X}", u32::from(c));
    }
}
