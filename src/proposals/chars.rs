//! The characters a proposal's words are held to. A person decides by
//! what they read, so what shows nothing either stays out or shows as its
//! code (`fold`), no two commands of a project may have names that read
//! alike, and marks stack on no character past what a letter needs.

use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

/// Unicode's default-ignorable code points (DerivedCoreProperties.txt),
/// which a text shows nothing of: the joiners, the marks that turn the
/// direction of text, variation selectors, Hangul fillers and tags.
const DEFAULT_IGNORABLE: [(char, char); 17] = [
    ('\u{AD}', '\u{AD}'),
    ('\u{34F}', '\u{34F}'),
    ('\u{61C}', '\u{61C}'),
    ('\u{115F}', '\u{1160}'),
    ('\u{17B4}', '\u{17B5}'),
    ('\u{180B}', '\u{180F}'),
    ('\u{200B}', '\u{200F}'),
    ('\u{202A}', '\u{202E}'),
    ('\u{2060}', '\u{206F}'),
    ('\u{3164}', '\u{3164}'),
    ('\u{FE00}', '\u{FE0F}'),
    ('\u{FEFF}', '\u{FEFF}'),
    ('\u{FFA0}', '\u{FFA0}'),
    ('\u{FFF0}', '\u{FFF8}'),
    ('\u{1BCA0}', '\u{1BCA3}'),
    ('\u{1D173}', '\u{1D17A}'),
    ('\u{E0000}', '\u{E0FFF}'),
];

/// Assigned and drawn, but as a blank or a box with nothing in it. The
/// last three fill a place in Egyptian and in Khitan writing.
const BLANK: [char; 6] = [
    '\u{2800}',
    '\u{FFFC}',
    '\u{1D159}',
    '\u{13441}',
    '\u{13442}',
    '\u{16FE4}',
];

/// The format characters that are never drawn and that the list above
/// leaves out: what sets a note apart from its text, and what puts
/// hieroglyphs in place. The rest are drawn, around a number.
const UNDRAWN: [(char, char); 2] = [('\u{FFF9}', '\u{FFFB}'), ('\u{13430}', '\u{1343F}')];

/// Whether `c` shows nothing of itself where it is written: a default-
/// ignorable code point, any other format character, one with nothing
/// assigned to it, one for private use, or one drawn as a blank.
pub fn shows_nothing(c: char) -> bool {
    let category = matches!(
        c.general_category(),
        GeneralCategory::Format
            | GeneralCategory::Unassigned
            | GeneralCategory::PrivateUse
            | GeneralCategory::Surrogate
    );
    category || BLANK.contains(&c) || ignorable(c)
}

fn ignorable(c: char) -> bool {
    let mut ranges = DEFAULT_IGNORABLE.iter();
    ranges.any(|&(a, b)| (a..=b).contains(&c))
}

/// Whether `c` shows nothing in any version of Unicode, which never gives
/// a meaning to the last two of each 65,536 code points and to 32 more.
fn never_drawn(c: char) -> bool {
    let no_character = u32::from(c) & 0xFFFE == 0xFFFE || ('\u{FDD0}'..='\u{FDEF}').contains(&c);
    let undrawn = UNDRAWN.iter().any(|&(a, b)| (a..=b).contains(&c));
    ignorable(c) || BLANK.contains(&c) || undrawn || no_character
}

/// The four that show nothing where they stand and that writing needs
/// all the same: the joiners, which a Persian word or a family of emoji
/// goes by, and the selectors between a sign's text and picture forms.
const SHAPING: [char; 4] = ['\u{200C}', '\u{200D}', '\u{FE0E}', '\u{FE0F}'];

/// The first character of `text` that whoever reads it would not see for
/// what it is: a control character other than those in `kept`, a line or
/// paragraph separator, or one that shows nothing and shapes no other.
/// For the plain text another computer sends, which shows as it came.
pub fn unseen(text: &str, kept: &[char]) -> Option<char> {
    text.chars().find(|&c| {
        (c.is_control() && !kept.contains(&c))
            || matches!(c, '\u{2028}' | '\u{2029}')
            || (shows_nothing(c) && !SHAPING.contains(&c))
    })
}

/// Whether `text` shows anything at all.
pub fn shows(text: &str) -> bool {
    text.chars()
        .any(|c| !c.is_whitespace() && !shows_nothing(c))
}

/// Whether there is nothing in `text` that anyone could read: white space,
/// control characters and characters that are never drawn. One that this
/// version of Unicode has no shape for, such as a new emoji or a company's
/// own sign, counts as something here, though `shows` can't tell.
pub fn blank(text: &str) -> bool {
    text.chars()
        .all(|c| c.is_whitespace() || c.is_control() || never_drawn(c))
}

/// Whether `c` is a space other than the plain one, such as a no-break
/// space: it reads as a space, and a shell doesn't take it for one.
pub fn odd_space(c: char) -> bool {
    c != ' ' && c.general_category() == GeneralCategory::SpaceSeparator
}

/// Whether `c` hides what it is from whoever reads it.
pub fn hides(c: char) -> bool {
    shows_nothing(c) || odd_space(c)
}

/// Small capitals, which read as the letters they are, and which neither
/// NFKC nor Unicode's confusable skeleton makes plain.
const SMALL_CAPITALS: [(char, char); 25] = [
    ('\u{262}', 'g'),
    ('\u{26A}', 'i'),
    ('\u{274}', 'n'),
    ('\u{280}', 'r'),
    ('\u{28F}', 'y'),
    ('\u{299}', 'b'),
    ('\u{29C}', 'h'),
    ('\u{29F}', 'l'),
    ('\u{1D00}', 'a'),
    ('\u{1D04}', 'c'),
    ('\u{1D05}', 'd'),
    ('\u{1D07}', 'e'),
    ('\u{1D0A}', 'j'),
    ('\u{1D0B}', 'k'),
    ('\u{1D0D}', 'm'),
    ('\u{1D0F}', 'o'),
    ('\u{1D18}', 'p'),
    ('\u{1D1B}', 't'),
    ('\u{1D1C}', 'u'),
    ('\u{1D20}', 'v'),
    ('\u{1D21}', 'w'),
    ('\u{1D22}', 'z'),
    ('\u{A730}', 'f'),
    ('\u{A731}', 's'),
    ('\u{A7AF}', 'q'),
];

/// The marks that go on a letter of any script, such as an accent or a
/// line under it. A script's own marks, which tell its words apart, stay.
const ACCENTS: [(char, char); 5] = [
    ('\u{300}', '\u{36F}'),
    ('\u{1AB0}', '\u{1AFF}'),
    ('\u{1DC0}', '\u{1DFF}'),
    ('\u{20D0}', '\u{20FF}'),
    ('\u{FE20}', '\u{FE2F}'),
];

/// A name as it reads, to tell it from another: its words one space
/// apart, each character in its usual form (NFKC: a fullwidth letter, a
/// ligature), a small capital as the letter it is, and without accents, so
/// a dotted capital I reads as an I. With `fold`, in one case, as Unicode
/// folds it: upper case then lower case gives ß as ss.
fn reads(name: &str, fold: bool) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let usual: String = words.join(" ").nfkc().collect();
    let cased = match fold {
        true => usual.to_uppercase().to_lowercase(),
        false => usual,
    };
    let small = |c: char| {
        SMALL_CAPITALS
            .iter()
            .find(|(s, _)| *s == c)
            .map(|(_, l)| *l)
    };
    let accent = |c: &char| ACCENTS.iter().any(|&(a, b)| (a..=b).contains(c));
    let plain = cased.nfd().filter(|c| !accent(c));
    plain.map(|c| small(c).unwrap_or(c)).nfc().collect()
}

/// Whether two names read alike: the same but for the spaces between
/// their words, case, accents or small capitals (`reads`), or alike to the
/// eye by Unicode's confusable skeleton, as Cyrillic е and Latin e are, or
/// a capital I and a small l.
pub fn alike(a: &str, b: &str) -> bool {
    let skeleton = |s: &str| unicode_security::skeleton(s).collect::<String>();
    let fold = |s: &str| s.to_uppercase().to_lowercase();
    let (a_as_is, b_as_is) = (reads(a, false), reads(b, false));
    let (a_folded, b_folded) = (reads(a, true), reads(b, true));
    a_folded == b_folded
        || skeleton(&a_as_is) == skeleton(&b_as_is)
        || skeleton(&a_folded) == skeleton(&b_folded)
        || fold(&skeleton(&a_as_is)) == fold(&skeleton(&b_as_is))
}

/// The most marks one character may carry in a name or a note. Two hold
/// any letter of a living language as Unicode composes it, such as the ệ
/// of Vietnamese; more stack up over the lines around it.
pub const MAX_MARKS: usize = 2;

/// Whether `c` is a mark drawn on the character before it, such as an
/// accent, and shows.
pub fn is_mark(c: char) -> bool {
    let mark = matches!(
        c.general_category(),
        GeneralCategory::NonspacingMark | GeneralCategory::EnclosingMark
    );
    mark && !shows_nothing(c)
}

/// How many marks the first character that carries more than MAX_MARKS
/// carries, if one does.
pub fn stacked(text: &str) -> Option<usize> {
    let mut run = 0;
    for c in text.chars() {
        match is_mark(c) {
            true => run += 1,
            false if run > MAX_MARKS => return Some(run),
            false => run = 0,
        }
    }
    (run > MAX_MARKS).then_some(run)
}

/// Whether `c`, outside ASCII, could pass for ASCII to a person reading a
/// command, which a shell doesn't read as what it looks like: a quote,
/// dash, bracket or other sign, such as a curly quote a shell takes for a
/// letter, or a letter Unicode's confusable skeleton draws as an ASCII
/// one, such as a Cyrillic а. A letter that looks like no ASCII one, such
/// as é, and a picture, such as ✓, are what they look like.
pub fn mimics(c: char) -> bool {
    if c.is_ascii() || is_mark(c) || hides(c) {
        return false;
    }
    let sign = c.general_category_group() == GeneralCategoryGroup::Punctuation
        || matches!(
            c.general_category(),
            GeneralCategory::MathSymbol
                | GeneralCategory::CurrencySymbol
                | GeneralCategory::ModifierSymbol
        );
    let mut one = [0; 4];
    sign || unicode_security::skeleton(c.encode_utf8(&mut one)).all(|k| k.is_ascii())
}

/// The ASCII character a reader takes `c` for, which isn't one itself:
/// what it is in its usual form (NFKC), such as a full-width one, the same
/// digit in another script, or what it is drawn like, such as a Cyrillic
/// letter or a dash. None for one that passes for no single one, such as
/// é.
pub fn taken_for(c: char) -> Option<char> {
    if c.is_ascii() || hides(c) {
        return None;
    }
    let mut one = [0; 4];
    only(std::iter::once(c).nfkc()).or_else(|| match c.general_category() {
        GeneralCategory::DecimalNumber => digit(c),
        GeneralCategory::DashPunctuation => Some('-'),
        // The full stop of Chinese and Japanese, which their input methods
        // type for a dot.
        _ if matches!(c, '\u{3002}' | '\u{FF61}') => Some('.'),
        _ => only(unicode_security::skeleton(c.encode_utf8(&mut one))),
    })
}

/// The first of `chars`, if it is ASCII and all there is.
fn only(mut chars: impl Iterator<Item = char>) -> Option<char> {
    let first = chars.next().filter(char::is_ascii)?;
    chars.next().is_none().then_some(first)
}

/// What a decimal digit of any script stands for. Unicode has each
/// script's ten in a row from zero on, and some of those rows side by side.
fn digit(c: char) -> Option<char> {
    let decimal = |code: u32| {
        let c = char::from_u32(code);
        c.is_some_and(|c| c.general_category() == GeneralCategory::DecimalNumber)
    };
    let before = (1..u32::from(c)).take_while(|back| decimal(u32::from(c) - back));
    char::from_digit(before.count() as u32 % 10, 10)
}

#[cfg(test)]
#[path = "chars_tests.rs"]
mod tests;
