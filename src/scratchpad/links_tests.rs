use super::*;

fn found(text: &str) -> Vec<String> {
    links(text).into_iter().map(|l| l.address).collect()
}

/// The one address in `text`, or "" without one.
fn one(text: &str) -> String {
    let all = found(text);
    assert!(all.len() < 2, "{text}: {all:?}");
    all.into_iter().next().unwrap_or_default()
}

#[test]
fn each_web_address_is_listed_once_in_the_order_they_come() {
    let text = "Seeds: https://seeds.example/tomato?sort=price#top\n\
                NAS http://nas:8080/share and HTTPS://Example.com\n\
                again https://seeds.example/tomato?sort=price#top";
    let want = [
        "https://seeds.example/tomato?sort=price#top",
        "http://nas:8080/share",
        "https://example.com",
    ];
    assert_eq!(found(text), want);
}

#[test]
fn what_a_sentence_puts_round_an_address_is_no_part_of_it() {
    for text in [
        "Read https://a.example/x.",
        "Read https://a.example/x, then dig.",
        "Is it https://a.example/x?",
        "https://a.example/x!!!",
        "(https://a.example/x)",
        "(see https://a.example/x).",
        "[https://a.example/x]",
        "<https://a.example/x>",
        "\"https://a.example/x\"",
        "“https://a.example/x”",
        "'https://a.example/x', 'seeds'",
        "['https://a.example/x','seeds']",
        "`https://a.example/x`",
        "**https://a.example/x**",
        "_https://a.example/x_",
        "[seeds](https://a.example/x)",
        "[https://a.example/x](https://a.example/x)",
        "{https://a.example/x}",
        "https://a.example/x|seeds",
        "https://a.example/x\u{2026}",
        r#"{"url":"https://a.example/x\nmore"}"#,
    ] {
        assert_eq!(one(text), "https://a.example/x", "{text}");
    }
    assert_eq!(one("https://a.example's beds"), "https://a.example");
    assert_eq!(one("https://a.example: beds"), "https://a.example");
    let two = "https://a.example/x,https://b.example;https://c.example/y;https://d.example";
    let each = ["https://a.example/x", "https://b.example"];
    assert_eq!(found(two)[..2], each);
    assert_eq!(found(two).len(), 4);
}

#[test]
fn what_an_address_can_hold_stays_in_it() {
    for address in [
        "https://en.wikipedia.org/wiki/Mint_(plant)",
        "https://en.wikipedia.org/wiki/Gardener's_Delight",
        "https://web.archive.org/web/2026/https://a.example/x",
        "https://a.example/x?back=https://b.example/&q=a,b;c",
        "https://a.example/~jdoe/x_y-z.html#a:b",
        "http://192.168.1.20:47821/",
        "http://[fe80::1]:8080/x",
        "http://localhost",
        "https://de.wikipedia.org/wiki/Köln",
        "https://bücher.example/日本",
    ] {
        assert_eq!(one(&format!("See {address} today")), address);
    }
}

#[test]
fn only_web_addresses_with_a_host_are_listed() {
    for text in [
        "",
        "a.example/x",
        "ftp://a.example/x",
        "file:///etc/passwd",
        "javascript:alert(1)//https",
        "mailto:jdoe@a.example",
        "xhttps://a.example/x",
        "view-http://a.example",
        "https://",
        "https://...",
        "https:///a.example/x",
        "https:/a.example/x",
        "http://?x",
        "http://a.example:99999/",
        "http://1.2.3.4.5/",
        "http://[nowhere]/",
    ] {
        assert_eq!(one(text), "", "{text}");
    }
}

/// A browser goes to the host after the `@`, and to the one a `%` spells.
#[test]
fn an_address_that_reads_as_another_place_than_it_opens_is_not_listed() {
    for text in [
        "https://bank.example@other.example/login",
        "https://bank.example:443@other.example/login",
        "https://jdoe:secret@a.example/",
        "https://%6fther.example/",
        "https://other%2Eexample/",
        "https://bank.example@other.example/https://bank.example/",
    ] {
        assert_eq!(one(text), "", "{text}");
    }
    // Past the host neither changes where it goes.
    for text in ["https://a.example/@jdoe", "https://a.example/a%20b?m=x@y"] {
        assert_eq!(one(text), text);
    }
}

/// Browsers read a backslash as a slash, and drop what shows nothing.
#[test]
fn an_address_ends_where_a_browser_would_read_on_otherwise() {
    let cut = "https://a.example";
    assert_eq!(one("https://a.example\\@b.example/"), cut);
    for hidden in ['\u{200b}', '\u{200d}', '\u{202e}', '\u{ad}', '\u{3164}'] {
        assert_eq!(one(&format!("https://a.example{hidden}.b.example/")), cut);
    }
    assert_eq!(one("https://a.example\t.b.example/"), cut);
}

/// Half of a host is another one. Between letters of two kinds the same
/// character ends a sentence.
#[test]
fn a_host_goes_on_over_the_dots_of_other_scripts() {
    for (text, want) in [
        ("https://a。example/x", "https://a.example/x"),
        (
            "https://www．a｡example:8443/x。",
            "https://www.a.example:8443/x",
        ),
        (
            "https://a.example。b.example/",
            "https://a.example.b.example/",
        ),
        ("https://例え。テスト/x", "https://例え.テスト/x"),
        ("https://例え。jp/x", "https://例え.jp/x"),
        ("https://www.例え。jp/x", "https://www.例え.jp/x"),
        ("詳しくはhttps://a.example。次の種", "https://a.example"),
        ("详见http://nas:8080。欢迎", "http://nas:8080"),
        ("https://a.example/x。次の種", "https://a.example/x"),
        ("https://bank。example@other.example/", ""),
    ] {
        assert_eq!(one(text), want, "{text}");
    }
    let shown = &links("https://a。example/x")[0];
    assert_eq!(&shown.address[..shown.host], "https://a.example");
    // Written in two ways it is one address.
    assert_eq!(found("https://a。example https://a.example").len(), 1);
}

/// A browser reads on over a picture in a host, so what comes before it is
/// half of one.
#[test]
fn an_address_whose_host_goes_on_after_a_symbol_is_left_out() {
    for text in [
        "https://i❤.ws/x",
        "https://i❤\u{fe0f}。ws",
        "https://i\u{1f469}\u{200d}\u{1f33e}.ws",
        "https://i❤❤x.ws",
        "https://a.b✓c.example",
    ] {
        assert_eq!(one(text), "", "{text}");
    }
    for text in [
        "https://a.example→next. Then dig.",
        "https://a.example ❤.",
        "https://a.example✓",
        "https://a.example❤, dig. Then water",
    ] {
        assert_eq!(one(text), "https://a.example", "{text}");
    }
    let two = found("https://a.example➜https://b.example");
    assert_eq!(two, ["https://a.example", "https://b.example"]);
}

/// A capital i looks like a small l, and a browser reads some numbers as
/// another address than a person does.
#[test]
fn a_host_reads_as_the_one_a_browser_opens() {
    for (text, want) in [
        (
            "https://www.paypaI.com/Login",
            "https://www.paypai.com/Login",
        ),
        ("HTTP://NAS:8080/Share", "http://nas:8080/Share"),
        ("http://192.168.010.1/x", "http://192.168.8.1/x"),
        ("http://3232235786:81/", "http://192.168.1.10:81/"),
        ("http://[FE80::0:1]:80/x", "http://[fe80::1]:80/x"),
        ("https://paypaI。com/x", "https://paypai.com/x"),
        (
            "https://BANKI.bücher.example/x",
            "https://banki.bücher.example/x",
        ),
    ] {
        let all = links(text);
        let [link] = &all[..] else {
            panic!("{text}: {all:?}")
        };
        assert_eq!(link.address, want, "{text}");
        let path = &want[link.host..];
        assert!(path.is_empty() || path.starts_with('/'), "{text}: {path}");
        // The very place that was written.
        let [listed, written] = [want, text].map(|t| Url::parse(t).unwrap());
        assert_eq!(listed.host_str(), written.host_str(), "{text}");
    }
    assert_eq!(found("https://A.example https://a.example").len(), 1);
}

/// Goes by the library that hands an address over.
#[test]
fn every_character_a_browser_reads_as_a_dot_is_known() {
    let dot = |c: &char| {
        let url = Url::parse(&format!("https://a{c}b/"));
        url.is_ok_and(|u| u.host_str() == Some("a.b"))
    };
    let other = ('\u{80}'..='\u{ffff}').filter(|c| !c.is_alphanumeric());
    assert_eq!(other.filter(dot).collect::<Vec<char>>(), DOTS);
}

#[test]
fn the_host_shown_is_the_host_a_browser_opens() {
    for text in [
        "https://a.example",
        "https://a.example:8443/x",
        "http://[::1]:80/x",
        "https://A.example?x",
        "https://\u{430}.example/x",
        "https://bücher.example#x",
    ] {
        let all = links(text);
        let [link] = &all[..] else {
            panic!("{text}: {all:?}")
        };
        let (_, host) = link.address[..link.host].split_once("://").unwrap();
        let host = match host.rsplit_once(':') {
            Some((name, port)) if port.parse::<u16>().is_ok() => name,
            _ => host,
        };
        let opens = Url::parse(&link.address).unwrap();
        assert_eq!(
            Some(url::Host::parse(host).unwrap().to_string()),
            opens.host().map(|h| h.to_string()),
            "{text}"
        );
        let rest = &link.address[link.host..];
        assert!(
            rest.is_empty() || rest.starts_with(['/', '?', '#']),
            "{text}"
        );
    }
}

#[test]
fn a_note_full_of_addresses_or_with_one_of_no_end_is_read_quickly() {
    use crate::scratchpad::MAX_BYTES;
    let started = std::time::Instant::now();
    let each = |n| format!("https://{n}.example,");
    let full: String = (0..MAX_BYTES / 22).map(each).collect();
    assert_eq!(links(&full).len(), MAX_BYTES / 22);
    // Longer than a browser can be started with on every system.
    let endless = format!("https://a.example/{}", "x".repeat(MAX_BYTES));
    assert_eq!(found(&endless), Vec::<String>::new());
    let long = format!("https://a.example/{}", "x".repeat(4_000));
    assert_eq!(one(&long), long);
    for again in [
        "https://a@",
        "https://a/(",
        "https://a,",
        "https://a/x)",
        "https://%",
    ] {
        links(&again.repeat(MAX_BYTES / again.len()));
    }
    // Each is read once: over and over, they would take minutes.
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
}
