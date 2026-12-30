use super::*;

fn me() -> InstanceSettings {
    let json = r#"{"id": "00000000-0000-0000-0000-000000000000", "name": "Studio",
        "projects_folder": "/dev", "port": 0}"#;
    serde_json::from_str(json).expect("settings with the rest left out read")
}

/// What `query` finds, as it is typed.
fn found(query: &str) -> Vec<Item> {
    find(&query.to_lowercase(), &me(), true)
}

#[test]
fn a_setting_is_found_by_what_other_apps_call_it() {
    let known = [
        ("rename", Item::Name),
        ("hostname", Item::Name),
        ("display name", Item::Name),
        ("ip", Item::Address),
        ("network", Item::Address),
        ("firewall", Item::Address),
        ("directory", Item::ProjectsFolder),
        ("default location", Item::ProjectsFolder),
        ("where do projects go", Item::ProjectsFolder),
        ("dark mode", Item::Theme),
        ("night", Item::Theme),
        ("colour scheme", Item::Theme),
        ("background color", Item::Theme),
        ("font size", Item::TextSize),
        ("zoom", Item::TextSize),
        ("larger text", Item::TextSize),
        ("ui scale", Item::TextSize),
        ("sidebar", Item::ListWidth),
        ("resize", Item::ListWidth),
        ("upgrade", Item::Updates),
        ("software update", Item::Updates),
        ("version", Item::Updates),
        ("polling interval", Item::Checks),
        ("auto refresh", Item::Checks),
        ("favourite", Item::Checks),
        ("export", Item::Backup),
        ("import settings", Item::Backup),
        ("move to a new computer", Item::Backup),
        ("suggestions", Item::Proposals),
        ("approve commands", Item::Proposals),
        ("llm", Item::Proposals),
        ("agent instructions", Item::Proposals),
        ("guidance", Item::Proposals),
        ("silence", Item::Sounds),
        ("do not disturb", Item::Sounds),
        ("volume", Item::Sounds),
        ("alerts", Item::Notifications),
        ("pop-ups", Item::Notifications),
        ("voice", Item::Notifications),
        ("clipboard", Item::Scratchpad),
        ("exclude", Item::Patterns),
        ("gitignore", Item::Patterns),
        ("hidden files", Item::BuiltIn),
        ("whitelist", Item::Always),
        ("exceptions", Item::Always),
        ("undo", Item::Recovery),
        ("trash", Item::Recovery),
        ("deleted files", Item::Recovery),
        ("version history", Item::Recovery),
        ("disk space", Item::Recovery),
        ("maximum size", Item::Recovery),
        ("deadline", Item::Timeout),
        ("time limit", Item::Timeout),
        ("validation", Item::Types),
        ("variables", Item::Types),
        ("debug", Item::Logs),
        ("log file", Item::Logs),
        ("troubleshooting", Item::Logs),
        ("tutorial", Item::Tours),
        ("onboarding", Item::Tours),
        ("robot", Item::Tours),
        ("api token", Item::ControlApi),
        ("automation", Item::ControlApi),
        ("ai assistant", Item::ControlApi),
        ("permissions", Item::ControlApi),
    ];
    let lost: Vec<_> = known
        .iter()
        .filter(|(query, item)| !found(query).contains(item))
        .map(|(query, item)| format!("{query}: {:?}, not {item:?}", found(query)))
        .collect();
    assert!(lost.is_empty(), "{}", lost.join("\n"));
}

/// By the start of a word: "ip" is in "scripts" and "clipboard" too.
#[test]
fn a_short_word_finds_little() {
    for (query, items) in [
        ("ip", &[Item::Address][..]),
        ("log", &[Item::Logs]),
        ("font", &[Item::TextSize]),
        ("port", &[Item::Address, Item::ControlApi]),
        ("ai", &[Item::Proposals, Item::ControlApi]),
        ("mute", &[Item::Sounds, Item::Notifications]),
        ("restore", &[Item::Backup, Item::Recovery]),
    ] {
        assert_eq!(found(query), items, "{query}");
    }
}

#[test]
fn what_no_setting_is_called_finds_none() {
    for query in ["zebra", "language", "wallpaper", "printer driver"] {
        assert_eq!(found(query), [], "{query}");
    }
}

#[test]
fn a_word_that_no_setting_has_leaves_the_others_to_go_by() {
    for (query, plain) in [
        ("stop sounds", "sounds"),
        ("make the text bigger", "text bigger"),
        ("view logs", "logs"),
        ("don't show tours", "tours"),
        ("dark zebra", "dark"),
    ] {
        assert_eq!(found(query), found(plain), "{query}");
        assert!(!found(query).is_empty(), "{query}");
    }
}

/// "display" is what people call the theme and the text size too.
#[test]
fn a_setting_with_more_of_the_words_leaves_out_one_with_fewer() {
    assert_eq!(found("display"), [Item::Name, Item::Theme, Item::TextSize]);
    assert_eq!(found("display name"), [Item::Name]);
}

#[test]
fn the_form_of_a_word_and_the_words_round_it_make_no_difference() {
    for (query, plain) in [
        ("themes", "theme"),
        ("Fonts", "font"),
        ("muted", "mute"),
        ("muting", "mute"),
        ("renamed", "rename"),
        ("turn off the sounds", "sounds"),
        ("How do I change my font?", "font"),
        ("disable tours", "tours"),
        ("time-out", "time out"),
    ] {
        assert_eq!(found(query), found(plain), "{query}");
        assert!(!found(query).is_empty(), "{query}");
    }
}

/// Such words count where nothing else is typed, and alone they don't leave
/// the window empty before the rest is typed.
#[test]
fn a_question_that_has_only_begun_hides_nothing() {
    assert_eq!(found("change"), [Item::Checks]);
    assert_eq!(found("turn off").len(), ITEMS.len());
}

#[test]
fn the_name_of_a_tab_finds_all_it_has() {
    for (query, tab) in [
        ("general", General),
        ("ignore list", Ignores),
        ("advanced", Advanced),
    ] {
        assert_eq!(found(query), on(tab), "{query}");
        assert!(on(tab).iter().all(|item| item.tab() == tab));
    }
}

#[test]
fn what_its_user_named_or_can_choose_is_found_too() {
    let mut me = me();
    me.extra_ignores = vec!["*.blend1".into()];
    me.always_include = vec![".envrc".into()];
    for (query, item) in [
        ("blend1", Item::Patterns),
        ("envrc", Item::Always),
        ("node_modules/", Item::BuiltIn),
        ("cargo.toml", Item::Conditional),
        ("high contrast", Item::Theme),
        ("chalkboard", Item::Theme),
    ] {
        assert_eq!(find(query, &me, true), [item], "{query}");
    }
}

/// A copy that runs from its source folder has no such part.
#[test]
fn updates_are_found_only_where_there_are_any() {
    assert_eq!(find("upgrade", &me(), true), [Item::Updates]);
    assert_eq!(find("upgrade", &me(), false), []);
}
