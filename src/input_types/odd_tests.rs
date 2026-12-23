use super::super::{CustomType, InputType, find};

/// Why a value of one of the app's own types is refused, without the rule.
fn why(id: &str, value: &str) -> String {
    let kind = find(id).unwrap();
    kind.check(value, None).expect_err(value)
}

const DIGITS: &str = "Not all of its digits are the plain ones from 0 to 9. Others, such as \
                      full-width digits, can look the same. Type plain ones instead.";
const LETTERS: &str = "One of its letters only looks like a plain one from a to z. Type plain \
                       ones instead.";

fn looks_like(named: &str, plain: &str) -> String {
    format!("It has {named}, which only looks like a plain {plain}. Type a plain one instead.")
}

fn hidden(code: &str) -> String {
    format!("It has a character that doesn't show, {code}. Remove it, or type the value again.")
}

/// Whoever typed one of these sees an address in the box, just as the rule
/// asks for.
#[test]
fn an_address_that_only_looks_right_is_told_why() {
    let full_width_dot = looks_like("`．` (U+FF0E)", "dot");
    let ideographic = looks_like("`。` (U+3002)", "dot");
    let colon = looks_like("`：` (U+FF1A)", "`:`");
    for (value, said) in [
        ("１９２.１６８.１.２０", DIGITS),
        ("１９２．１６８．１．２０", DIGITS),
        ("192．168．1．20", &full_width_dot),
        ("192。168。1。20", &ideographic),
        ("١٩٢.١٦٨.١.٢٠", DIGITS),
        ("192.168.1.20\u{200B}", &hidden("U+200B")),
        ("\u{FEFF}192.168.1.20", &hidden("U+FEFF")),
        ("f\u{435}80::1", LETTERS),
        ("fe80：:1", &colon),
    ] {
        assert_eq!(why("ip", value), said, "{value:?}");
    }
    // After the rule, in the words of every such error.
    let said = InputType::builtin("ip").check("192．168.1.20", None);
    assert_eq!(
        said.unwrap_err(),
        format!("must be an IP address, such as 192.168.1.20. {full_width_dot}")
    );
}

#[test]
fn every_type_of_plain_characters_tells_them_from_others() {
    let dash = |c: char| looks_like(&format!("`{c}` (U+{:04X})", u32::from(c)), "`-`");
    for (id, value, said) in [
        ("integer", "４２", DIGITS.to_string()),
        ("integer", "\u{2212}5", dash('\u{2212}')),
        ("integer", "42\u{7F}", hidden("U+007F")),
        ("number", "3．14", looks_like("`．` (U+FF0E)", "dot")),
        ("number", "3.1٤", DIGITS.into()),
        ("date", "2026–03–09", dash('–')),
        ("date", "2026—03—09", dash('—')),
        ("date", "2026-03-0\u{1D7D7}", DIGITS.into()),
        ("date", "2026-03-0٩", DIGITS.into()),
        ("boolean", "ｔrue", LETTERS.into()),
        (
            "email",
            "ada＠example.com",
            looks_like("`＠` (U+FF20)", "`@`"),
        ),
        ("email", "ada@ex\u{AD}ample.com", hidden("U+00AD")),
        ("name", "rel\u{435}ase", LETTERS.into()),
        (
            "url",
            "https：//example.com",
            looks_like("`：` (U+FF1A)", "`:`"),
        ),
        ("url", "https://exam\u{200B}ple.com", hidden("U+200B")),
    ] {
        assert_eq!(why(id, value), said, "{id}: {value:?}");
    }
}

/// The rule ends in an example, with the full stop of its sentence right
/// after it. So a value that ends in one looks just like the example.
#[test]
fn a_dot_at_the_end_is_told_whichever_it_is() {
    let dot = "It has a dot at the end: leave the dot out.";
    for (id, value) in [
        ("ip", "192.168.1.20."),
        ("ip", "192.168.1.20。"),
        ("ip", "fe80::1｡"),
        ("ip", "１９２．１６８．１．２０．"),
        ("integer", "42."),
        ("integer", "42。"),
        ("number", "3.14。"),
        ("date", "2026-03-09."),
        ("boolean", "true."),
        ("email", "ada@example.com。"),
        ("url", "https://example.com."),
    ] {
        assert_eq!(why(id, value), dot, "{id}: {value:?}");
    }
    // Only where it would fit without.
    for (id, value) in [("ip", "localhost."), ("ip", "10.0.0.5.."), ("integer", ".")] {
        assert_eq!(why(id, value), "", "{id}: {value:?}");
    }
    // However many there are, as a program may send them.
    assert_eq!(why("date", &".".repeat(200_000)), "");
}

/// These look as wrong as they are, or would be refused with the plain
/// character too.
#[test]
fn what_anyone_can_see_is_left_to_the_rule() {
    for (id, value) in [
        ("integer", "4.5"),
        ("integer", "ten"),
        ("integer", "1\u{A0}000"),
        ("integer", "‘42’"),
        ("integer", "４２e"),
        ("number", "½"),
        ("ip", "localhost"),
        ("ip", "192.168.1.é"),
        ("name", "café"),
        ("date", "2026年"),
        ("url", "ftp://example.com/。"),
        ("url", "example.com/\u{200B}"),
    ] {
        assert_eq!(why(id, value), "", "{id}: {value:?}");
    }
    // The rest of a web address is free.
    let rest = find("url").unwrap().check("https://example.com/。", None);
    assert_eq!(rest, Ok(()));
}

/// What is wrong with the value its user sees comes before how it is
/// written.
#[test]
fn a_reason_anyone_can_see_comes_first() {
    for (id, plain, value) in [
        ("ip", "10.0.0.300", "１０.0.0.３００"),
        ("ip", "10.0.0.05", "10．0．0．05"),
        ("integer", "042", "０４２"),
        ("integer", "42 ", "４２ "),
        ("date", "2026-02-30", "2026–02–30"),
    ] {
        let said = why(id, plain);
        assert!(!said.is_empty(), "{id}: {plain:?}");
        assert_eq!(why(id, value), said, "{id}: {value:?}");
    }
}

/// The value can be a secret, a PIN for one.
#[test]
fn neither_the_value_nor_a_letter_or_digit_of_it_is_repeated() {
    for (id, value, odd) in [
        ("integer", "49２７", "２"),
        ("integer", "49٧1", "٧"),
        ("name", "hunt\u{435}r2", "\u{435}"),
    ] {
        let said = why(id, value);
        assert!(!said.contains(odd) && !said.contains(value), "{said}");
    }
}

/// A pattern can take any character, so there the odd one is the reason
/// only where the plain one would fit.
#[test]
fn a_type_of_ones_own_tells_them_too() {
    let of = |pattern: &str, several_lines| CustomType {
        id: uuid::Uuid::nil(),
        name: "Mine".into(),
        pattern: pattern.into(),
        ignore_case: false,
        several_lines,
        allow_empty: false,
        valid: vec![],
        invalid: vec![],
    };
    let year = |several_lines| of("[0-9]{4}", several_lines);
    let one = |value: &str| year(false).check(value).unwrap_err();
    assert_eq!(one("２０２６"), DIGITS);
    assert_eq!(one("٢٠٢٦"), DIGITS);
    assert_eq!(one("2026\u{200B}"), hidden("U+200B"));
    assert_eq!(one("2026。"), "It has a dot at the end: leave the dot out.");
    assert_eq!(one("２０"), "");
    assert_eq!(one("in ２０２６"), "");
    let lines = year(true).check("2026\n２０２７").unwrap_err();
    assert_eq!(lines, format!("Line 2 does not fit. {DIGITS}"));
    let lines = year(true).check("2026\nnext").unwrap_err();
    assert_eq!(lines, "Line 2 does not fit.");

    // Letters it asks for are no odd ones, though some look like others.
    let word = of("[а-я]+", false);
    let said = word.check("привет\u{200B}").unwrap_err();
    assert_eq!(said, hidden("U+200B"));
    assert_eq!(word.check("привет1").unwrap_err(), "");
}
