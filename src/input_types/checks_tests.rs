//! The types whose rules take more than a line, through the types
//! themselves, so that what a rule says of a value is what a run is told.

use super::super::find;

fn fits(id: &str, value: &str) -> bool {
    find(id).unwrap().check(value, None).is_ok()
}

fn reason(id: &str, value: &str) -> String {
    find(id).unwrap().check(value, None).unwrap_err()
}

const ZERO_IN_FRONT: &str =
    "It starts with a zero it doesn't need, which some programs read as a number in base 8.";

#[test]
fn whole_numbers() {
    for v in ["0", "7", "-7", "70", "-0", "999999999999999999"] {
        assert!(fits("integer", v), "{v}");
    }
    for v in ["+7", "--7", "-", "7-", "1 000", "1_000", "٣", "0x1F", "7.0"] {
        assert!(!fits("integer", v), "{v}");
    }
    // A shell's arithmetic reads 010 as eight and stops at 08.
    for v in ["007", "08", "-010", "00"] {
        assert_eq!(reason("integer", v), ZERO_IN_FRONT, "{v}");
    }
    assert_eq!(
        reason("integer", "1234567890123456789"),
        "It has more than 18 digits."
    );
}

#[test]
fn numbers() {
    for v in ["0", "-0.5", "3.14", "42", "0.000001", "100.0", "0.0"] {
        assert!(fits("number", v), "{v}");
    }
    for v in ["007", "01.5", "-00.5"] {
        assert_eq!(reason("number", v), ZERO_IN_FRONT, "{v}");
    }
    for v in [
        "1.", ".5", "1.2.3", "-.5", "+1.5", "1e3", "inf", "1,5", "٣.١",
    ] {
        assert!(!fits("number", v), "{v}");
    }
    assert!(!fits("number", "1234567890123456789.5"));
    assert!(!fits("number", "0.1234567890123456789"));
}

#[test]
fn dates_are_real_days() {
    for v in [
        "2026-03-09",
        "2024-02-29",
        "2000-02-29",
        "1999-12-31",
        "0001-01-01",
    ] {
        assert!(fits("date", v), "{v}");
    }
    for v in [
        "2026-3-9",
        "26-03-09",
        "2026/03/09",
        "20260309",
        "2026-03-09T10:00",
        "2026-03-0٩",
    ] {
        assert_eq!(reason("date", v), "", "{v}");
    }
    for v in [
        "2026-02-29",
        "1900-02-29",
        "2026-04-31",
        "2026-13-01",
        "2026-00-10",
        "2026-01-00",
    ] {
        assert_eq!(reason("date", v), "There is no such day.", "{v}");
    }
}

#[test]
fn email_addresses_are_the_plain_kind() {
    for v in [
        "ada@example.com",
        "first.last+tag@mail.example.org",
        "a_b%c-d@sub.domain.example.co",
        "A@EXAMPLE.COM",
        "x@1example.io",
    ] {
        assert!(fits("email", v), "{v}");
    }
    for v in [
        "ada",
        "@example.com",
        "ada@",
        "ada@example",
        "ada@@example.com",
        "a@b@example.com",
        "ada@.example.com",
        "ada@example..com",
        "ada@example.c",
        "ada@example.c0m",
        "ada@-example.com",
        "ada@example-.com",
        ".ada@example.com",
        "ada.@example.com",
        "a..b@example.com",
        "\"ada\"@example.com",
        "ada@[127.0.0.1]",
        "Ada <ada@example.com>",
        "ada@example.com, bob@example.com",
        "a b@example.com",
        "adä@example.com",
        // A command could take it for an option.
        "-rf@example.com",
    ] {
        assert!(!fits("email", v), "{v}");
    }
    let long = format!("{}@example.com", "a".repeat(65));
    assert!(!fits("email", &long));
}

#[test]
fn web_addresses_start_with_http_and_name_a_host() {
    for v in [
        "https://example.com",
        "http://example.com/",
        "HTTPS://Example.com/Docs?page=2#top",
        "http://localhost:8080/a/b",
        "http://127.0.0.1:47821/v1/commands",
        "http://[::1]:8080/",
        "https://example.com/path%20with/escapes?q=a+b&x=%C3%A9",
    ] {
        assert!(fits("url", v), "{v}");
    }
    for v in [
        "example.com",
        "//example.com",
        "ftp://example.com",
        "file:///etc/hosts",
        "https://",
        "https:///path",
        "https://exa mple.com",
        "https://example.com/a b",
        "https://user:secret@example.com",
        "https://example.com:port",
        "https://example.com:99999",
        "https://.example.com",
        "https://example.com.",
        "https://-example.com",
        "https://[::1",
        "https://[]",
        "http://exa_mple.com",
        "javascript:alert(1)",
    ] {
        assert!(!fits("url", v), "{v}");
    }
}

#[test]
fn simple_names_cannot_pass_for_an_option_or_a_path() {
    for v in [
        "a",
        "release-2.4",
        "my_branch",
        "V1.0.3",
        "9lives",
        "a.b-c_d",
    ] {
        assert!(fits("name", v), "{v}");
    }
    for v in [
        "-rf",
        ".hidden",
        "_x",
        "a b",
        "a/b",
        "a\\b",
        "a:b",
        "$(whoami)",
        "né",
        "a;b",
        "a*",
    ] {
        assert!(!fits("name", v), "{v}");
    }
}

#[test]
fn json_is_one_whole_value() {
    for v in [
        "{}",
        "[]",
        "null",
        "true",
        "-1.5e3",
        "\"text\"",
        " {\"a\": {\"b\": [1, 2, {\"c\": null}]}} ",
    ] {
        assert!(fits("json", v), "{v}");
    }
    for v in [
        "{",
        "{} {}",
        "[1 2]",
        "{\"a\":}",
        "'text'",
        "nul",
        "01",
        "{\"a\": 1,}",
        " ",
    ] {
        assert!(!fits("json", v), "{v}");
    }
    let why = reason("json", "[1, 2,]");
    assert!(why.starts_with("The first problem: "), "{why}");
    assert!(why.contains("line 1 column 7"), "{why}");
    // The reason goes into logs, where no value may show.
    assert!(!reason("json", "{\"password\": hunter2}").contains("hunter2"));
}
