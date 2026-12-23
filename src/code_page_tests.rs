use super::*;

/// What code page 1252 makes of these, and of the circle what 874 does:
/// measured on Windows 11 on 2026-12-20, the signs a batch file reads on
/// 2026-12-23.
pub(crate) fn measured(c: char) -> Option<char> {
    Some(match c {
        '\u{FF02}' | '\u{2033}' | '\u{30E}' => '"',
        '\u{FF3C}' | '\u{2216}' => '\\',
        '\u{FF0E}' => '.',
        '\u{FF0F}' | '\u{2215}' => '/',
        '\u{FF0D}' | '\u{2010}' => '-',
        '\u{FF1A}' => ':',
        '\u{FF06}' => '&',
        '\u{FF5C}' => '|',
        '\u{FF1C}' => '<',
        '\u{FF1E}' => '>',
        '\u{FF05}' => '%',
        '\u{FF01}' => '!',
        '\u{3000}' | '\u{2003}' => ' ',
        '\u{25CB}' => '\t',
        '\u{142}' => 'l',
        _ => return None,
    })
}

#[test]
fn a_text_is_read_with_each_look_alike_as_the_ascii_character_it_becomes() {
    let read = Reading::by("data／．．／x", measured).unwrap();
    assert_eq!(read.text, "data/../x");
    // Each once, in the order they come.
    assert_eq!(read.fits, [('\u{FF0F}', '/'), ('\u{FF0E}', '.')]);
    assert_eq!(
        read.said(),
        "`/` for `／` (U+FF0F) and `.` for `．` (U+FF0E)"
    );
    assert_eq!(read.becomes(|to| to == '.'), Some('\u{FF0E}'));
    assert_eq!(read.becomes(|to| to == '"'), None);

    // What stays as it is, or is lost, makes no second reading.
    for same in ["", "Fix the login page", "na\u{EF}ve caf\u{E9} \u{4E2D}"] {
        assert_eq!(Reading::by(same, measured), None, "{same:?}");
    }
    // ASCII is ASCII in every code page, whatever is said of it.
    assert_eq!(Reading::by("a \"b\" \\", |_| Some('x')), None);
}

#[test]
fn what_became_what_is_said_in_a_few_words_however_many_there_are() {
    let said = |text: &str| Reading::by(text, measured).unwrap().said();
    assert_eq!(said("a＂b"), "a double quote for `＂` (U+FF02)");
    assert_eq!(
        said("＼．／"),
        "a backslash for `＼` (U+FF3C), `.` for `．` (U+FF0E) and `/` for `／` (U+FF0F)"
    );
    assert_eq!(
        said("＼．／：－"),
        "a backslash for `＼` (U+FF3C), `.` for `．` (U+FF0E), `/` for `／` (U+FF0F) and 2 more"
    );
    // One with no look of its own goes by its number.
    assert_eq!(said("a\u{3000}b"), "a space for the character U+3000");
    assert_eq!(said("e\u{30E}"), "a double quote for the character U+030E");
    assert_eq!(said("a\u{25CB}"), "a tab for `\u{25CB}` (U+25CB)");
}

#[test]
fn a_character_is_named_by_its_look_and_number_or_by_its_number_alone() {
    assert_eq!(named('\u{FF02}'), "`＂` (U+FF02)");
    assert_eq!(named('\u{A5}'), "`¥` (U+00A5)");
    for (hidden, code) in [
        ('\u{AD}', "U+00AD"),
        ('\u{30E}', "U+030E"),
        ('\u{A0}', "U+00A0"),
    ] {
        assert_eq!(named(hidden), format!("the character {code}"));
    }
    assert_eq!(plain('"'), "a double quote");
    assert_eq!(plain('\\'), "a backslash");
    assert_eq!(plain('-'), "`-`");
    assert_eq!(plain('\r'), "a control character");
}

#[test]
fn powershell_puts_quotes_around_white_space_it_knows() {
    for space in [' ', '\t', '\n', '\u{A0}', '\u{2003}', '\u{3000}'] {
        assert!(powershell_space(space), "U+{:04X}", u32::from(space));
    }
    // A circle that one code page makes a tab of, and blanks that are no
    // white space to it.
    for other in ['\u{25CB}', '\u{200B}', '\u{2800}', '\u{FEFF}', 'a'] {
        assert!(!powershell_space(other), "U+{:04X}", u32::from(other));
    }
    assert!(parts(' ') && parts('\t') && !parts('\n') && !parts('-'));
}

/// Only Windows hands a program its arguments in a code page.
#[cfg(not(windows))]
#[test]
fn no_other_system_reads_a_text_a_second_way() {
    assert_eq!(ascii_for('\u{FF02}'), None);
    assert_eq!(Reading::by("a＂ --flag ＂b＼", ascii_for), None);
}

/// What Windows did on the day the rules were written. The rules ask it
/// again at each run, so a table that changes only fails this.
#[cfg(windows)]
#[test]
fn windows_fits_look_alikes_to_what_a_program_reads_as_its_own() {
    use windows_sys::Win32::Globalization::IsValidCodePage;
    let fits = |page: u32, pairs: &[(char, Option<char>)]| {
        // SAFETY: takes a number and only reads what is installed.
        if unsafe { IsValidCodePage(page) } == 0 {
            return;
        }
        for (c, to) in pairs {
            assert_eq!(
                fitted_in(page, *c),
                *to,
                "U+{:04X} on {page}",
                u32::from(*c)
            );
        }
    };
    fits(
        1252,
        &[
            ('\u{FF02}', Some('"')),
            ('\u{2BA}', Some('"')),
            ('\u{30E}', Some('"')),
            ('\u{FF3C}', Some('\\')),
            ('\u{2216}', Some('\\')),
            ('\u{FF0E}', Some('.')),
            ('\u{FF0F}', Some('/')),
            ('\u{2215}', Some('/')),
            ('\u{FF0D}', Some('-')),
            ('\u{FF06}', Some('&')),
            ('\u{FF5C}', Some('|')),
            ('\u{FF1C}', Some('<')),
            ('\u{FF1E}', Some('>')),
            ('\u{FF05}', Some('%')),
            ('\u{FF01}', Some('!')),
            ('\u{3000}', Some(' ')),
            // Its own characters stay, and what it has nothing like is
            // lost.
            ('\u{E9}', None),
            ('\u{201C}', None),
            ('\u{20AC}', None),
            ('\u{4E2D}', None),
            ('\u{1F600}', None),
        ],
    );
    // A double-byte page has the full-width forms as its own.
    fits(
        932,
        &[
            ('\u{A5}', Some('\\')),
            ('\u{AD}', Some('-')),
            ('\u{FF02}', None),
            ('\u{FF3C}', None),
            ('\u{3000}', None),
            ('\u{4E2D}', None),
        ],
    );
    fits(949, &[('\u{20A9}', Some('\\'))]);
    fits(874, &[('\u{25CB}', Some('\t')), ('\u{FF02}', Some('"'))]);
    fits(65001, &[('\u{FF02}', None), ('\u{FF3C}', None)]);
    // Whatever this computer's own page is, ASCII is never asked about.
    assert!(('\0'..='\u{7F}').all(|c| ascii_for(c).is_none()));
}
