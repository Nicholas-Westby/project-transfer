use super::*;

#[test]
fn an_edit_is_stamped_after_the_text_it_replaces() {
    // That text came from a computer whose clock runs ahead.
    let ahead = Description {
        text: "From the other computer".into(),
        at_ms: 1_000,
    };
    let mine = Description::edited("Mine", &ahead, 400);
    assert_eq!(mine.at_ms, 1_001);
    assert_eq!(ahead.newer(&mine), mine);
    assert_eq!(Description::edited("Later", &mine, 5_000).at_ms, 5_000);
}

// Before Linux had a value of its own it said it was a Mac, so other
// computers sent it names and commands meant for one.
#[cfg(target_os = "linux")]
#[test]
fn linux_says_it_runs_linux() {
    assert_eq!(Os::current(), Os::Linux);
}

#[test]
fn only_linux_tells_names_apart_by_case() {
    assert!(Os::MacOs.ignores_case() && Os::Windows.ignores_case());
    assert!(!Os::Linux.ignores_case());
}

#[test]
fn a_description_from_elsewhere_is_cut_to_length() {
    let long = Description {
        text: "x".repeat(MAX_DESCRIPTION_CHARS + 50),
        at_ms: 2,
    };
    let kept = Description::default().newer(&long);
    assert_eq!(kept.text.chars().count(), MAX_DESCRIPTION_CHARS);
    assert!(long.replaces(&Description::default()));
    assert!(!Description::default().replaces(&long));
}

#[test]
fn settings_from_another_version_load_with_the_list_in_manual_order() {
    let read = |extra: serde_json::Value| -> InstanceSettings {
        let mut v = serde_json::json!({
            "id": uuid::Uuid::nil(),
            "name": "Desk",
            "projects_folder": "/dev",
        });
        v.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        serde_json::from_value(v).unwrap()
    };
    // Saved before there was a choice.
    let older = read(serde_json::json!({}));
    assert_eq!(older.project_sort, ProjectSort::Manual);
    assert!(older.project_order.is_empty());
    // Saved by a later version with a sort this one doesn't know.
    let later = read(serde_json::json!({ "project_sort": "Size" }));
    assert_eq!(later.project_sort, ProjectSort::Manual);
    let named = read(serde_json::json!({ "project_sort": "Name" }));
    assert_eq!(named.project_sort, ProjectSort::Name);
}
