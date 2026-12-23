use super::*;

fn why(query: &str) -> String {
    let reply = only(query, "computer").expect_err("read");
    assert_eq!(reply.status, 400, "{query}");
    let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
    body["error"].as_str().unwrap().to_string()
}

#[test]
fn a_value_reads_as_it_was_before_it_was_encoded() {
    let read = |query: &str| only(query, "computer").unwrap_or_else(|_| panic!("{query}"));
    assert_eq!(read(""), None);
    assert_eq!(read("computer=Desktop").as_deref(), Some("Desktop"));
    // As curl and most libraries write a space, and as forms do.
    for query in ["computer=Desktop%20Swift", "computer=Desktop+Swift"] {
        assert_eq!(read(query).as_deref(), Some("Desktop Swift"));
    }
    assert_eq!(read("computer=B%C3%BCro%2b1").as_deref(), Some("Büro+1"));
    assert_eq!(read("computer=a%3Db%26c&").as_deref(), Some("a=b&c"));
}

/// Answered with this computer's own list, a program would take it for
/// the other computer's.
#[test]
fn anything_else_is_a_mistake_and_says_which() {
    assert!(why("name=Desktop").contains("`name`"));
    assert!(why("computer=Desktop&project=garden").contains("`project`"));
    assert!(why("computer=a&computer=b").contains("once"));
    for empty in ["computer", "computer=", "computer=%20"] {
        assert!(why(empty).contains("name or id"), "{empty}");
    }
    for odd in ["computer=100%", "computer=%zz", "computer=%C3"] {
        assert!(why(odd).contains("percent"), "{odd}");
    }
}
