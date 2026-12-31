use super::*;

const TAKES: [&str; 3] = ["computer", "project", BRIEF];

fn why(query: &str) -> String {
    let reply = Query::read(query, &TAKES).expect_err("read");
    assert_eq!(reply.status, 400, "{query}");
    reply.why()
}

#[test]
fn a_value_reads_as_it_was_before_it_was_encoded() {
    let read = |query: &str| {
        let read = Query::read(query, &TAKES).unwrap_or_else(|_| panic!("{query}"));
        read.get("computer").map(String::from)
    };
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
    assert_eq!(
        why("name=Desktop"),
        "This path takes only \"computer\", \"project\" and \"brief\" after its ?, not `name`."
    );
    let one = Query::read("brief", &["computer"]).unwrap_err().why();
    assert!(one.contains("only \"computer\" after"), "{one}");
    assert!(why("computer=a&computer=b").contains("once"));
    assert!(why("brief&brief=true").contains("once"));
    for empty in ["computer", "computer=", "computer=%20"] {
        assert!(why(empty).contains("which one"), "{empty}");
    }
    for odd in ["computer=100%", "computer=%zz"] {
        assert!(why(odd).contains("percent"), "{odd}");
    }
    // So `é` arrives from Git Bash, in the code page of the computer.
    let odd = why("project=caf%E9");
    assert!(odd.contains("isn't UTF-8"), "{odd}");
    assert!(
        odd.ends_with("--data-urlencode \"project@<path>\"."),
        "{odd}"
    );
}

#[test]
fn several_may_be_given_and_brief_needs_no_value() {
    let read = |query: &str| Query::read(query, &TAKES).unwrap_or_else(|_| panic!("{query}"));
    let both = read("project=garden&brief&computer=Desktop");
    let named = [both.get("computer"), both.get("project")];
    assert_eq!(named, [Some("Desktop"), Some("garden")]);
    assert!(both.brief());
    for on in ["brief", "brief=", "brief=true", "brief=1"] {
        assert!(read(on).brief(), "{on}");
    }
    for off in ["", "brief=false", "brief=0", "project=brief"] {
        assert!(!read(off).brief(), "{off}");
    }
    assert!(why("brief=yes%20please").contains("without a value"));
}
