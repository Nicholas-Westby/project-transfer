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

#[test]
fn settings_from_before_checks_for_changes_check_every_quarter_hour() {
    let read = |watch: Option<serde_json::Value>| -> InstanceSettings {
        let mut v = serde_json::json!({
            "id": uuid::Uuid::nil(),
            "name": "Desk",
            "projects_folder": "/dev",
        });
        if let Some(w) = watch {
            v["watch"] = w;
        }
        serde_json::from_value(v).unwrap()
    };
    let older = read(None);
    assert_eq!(older.watch, Watch::default());
    assert!(older.watch.on && older.watch.starred.is_empty());
    assert_eq!(older.watch.every_min, 15);
    // A part missing keeps the rest.
    let part = read(Some(serde_json::json!({ "on": false })));
    assert!(!part.watch.on);
    assert_eq!(part.watch.every_min, 15);
    // A value this version can't read is forgotten, not fatal.
    let odd = read(Some(serde_json::json!({ "every_min": "often" })));
    assert_eq!(odd.watch, Watch::default());
}

#[test]
fn settings_from_another_version_keep_the_list_small() {
    let read = |width: Option<serde_json::Value>| -> InstanceSettings {
        let mut v = serde_json::json!({
            "id": uuid::Uuid::nil(),
            "name": "Desk",
            "projects_folder": "/dev",
        });
        if let Some(w) = width {
            v["list_width"] = w;
        }
        serde_json::from_value(v).unwrap()
    };
    assert_eq!(read(None).list_width, ListWidth::Small);
    let later = read(Some(serde_json::json!("Huge")));
    assert_eq!(later.list_width, ListWidth::Small);
    let dragged = read(Some(serde_json::json!({ "Resizable": 312.0 })));
    assert_eq!(dragged.list_width, ListWidth::Resizable(312.0));
    let back = serde_json::to_value(&dragged).unwrap();
    assert_eq!(
        back["list_width"],
        serde_json::json!({ "Resizable": 312.0 })
    );
}

#[test]
fn the_text_size_reads_from_any_version_and_older_ones_read_it() {
    let read = |v: serde_json::Value| -> InstanceSettings { serde_json::from_value(v).unwrap() };
    let base = serde_json::json!({
        "id": uuid::Uuid::nil(),
        "name": "Desk",
        "projects_folder": "/dev",
    });
    // From before text size: as made.
    assert_eq!(read(base.clone()).text_size, TextSize(100));
    let with = |size: serde_json::Value| {
        let mut v = base.clone();
        v["text_size"] = size;
        v
    };
    assert_eq!(read(with(serde_json::json!(150))).text_size, TextSize(150));
    // A value this version can't read is forgotten, not fatal.
    assert_eq!(
        read(with(serde_json::json!("huge"))).text_size,
        TextSize(100)
    );
    // Saved as a plain number, which a copy from before this change passes
    // over as it does any field it doesn't know.
    let saved = serde_json::to_value(read(with(serde_json::json!(125)))).unwrap();
    assert_eq!(saved["text_size"], serde_json::json!(125));
    let mut later = with(serde_json::json!(125));
    later["from_a_later_version"] = serde_json::json!({ "any": "thing" });
    assert_eq!(read(later).text_size, TextSize(125));
}

#[test]
fn a_zoom_factor_is_a_whole_percent_within_what_egui_zooms() {
    assert_eq!(TextSize::of(1.1), TextSize(110));
    assert_eq!(TextSize::of(1.2999), TextSize(130));
    assert_eq!(TextSize::of(9.0), TextSize(500));
    assert_eq!(TextSize(150).factor(), 1.5);
    assert_eq!(TextSize(0).factor(), 0.2);
}

/// `"theme"` as copies before the newer themes read it: strictly, three
/// names only.
#[derive(serde::Deserialize)]
#[allow(dead_code)] // Read only to see that it reads.
enum OldTheme {
    Dark,
    Light,
    System,
}

#[derive(serde::Deserialize)]
#[allow(dead_code)]
struct OldShape {
    #[serde(default = "old_dark")]
    theme: OldTheme,
}

fn old_dark() -> OldTheme {
    OldTheme::Dark
}

#[test]
fn every_theme_is_saved_so_a_copy_from_before_it_still_reads_the_file() {
    let base = serde_json::json!({
        "id": uuid::Uuid::nil(),
        "name": "Desk",
        "projects_folder": "/dev",
    });
    let mut s: InstanceSettings = serde_json::from_value(base).unwrap();
    for choice in ThemeChoice::ALL {
        s.theme = choice;
        let saved = serde_json::to_value(&s).unwrap();
        let old: Result<OldShape, _> = serde_json::from_value(saved.clone());
        assert!(old.is_ok(), "{choice:?} saved as {}", saved["theme"]);
        assert_eq!(saved["theme"], serde_json::to_value(choice.base()).unwrap());
        let back: InstanceSettings = serde_json::from_value(saved).unwrap();
        assert_eq!(back.theme, choice);
    }
}

#[test]
fn a_theme_from_an_older_or_a_newer_copy_reads_as_well_as_it_can() {
    let with = |keys: serde_json::Value| -> InstanceSettings {
        let mut v = serde_json::json!({
            "id": uuid::Uuid::nil(),
            "name": "Desk",
            "projects_folder": "/dev",
        });
        for (k, val) in keys.as_object().unwrap() {
            v[k] = val.clone();
        }
        serde_json::from_value(v).unwrap()
    };
    // From before themes were kept: the default.
    assert_eq!(with(serde_json::json!({})).theme, ThemeChoice::Dark);
    // From a copy that wrote "theme" alone: as before.
    for (name, choice) in [
        ("Dark", ThemeChoice::Dark),
        ("Light", ThemeChoice::Light),
        ("System", ThemeChoice::System),
    ] {
        assert_eq!(with(serde_json::json!({ "theme": name })).theme, choice);
    }
    // "look" names the choice; one this version doesn't know falls back
    // to "theme", and a "theme" it doesn't know is not fatal either.
    let both = serde_json::json!({ "theme": "Light", "look": "Cartoon" });
    assert_eq!(with(both).theme, ThemeChoice::Cartoon);
    let later = serde_json::json!({ "theme": "Light", "look": "Watercolour" });
    assert_eq!(with(later).theme, ThemeChoice::Light);
    let odd = serde_json::json!({ "theme": "Sepia" });
    assert_eq!(with(odd).theme, ThemeChoice::Dark);
}

#[test]
fn programs_may_transfer_unless_turned_off_whatever_version_saved_it() {
    let read = |v: Option<serde_json::Value>| -> InstanceSettings {
        let mut settings = serde_json::json!({
            "id": uuid::Uuid::nil(),
            "name": "Desk",
            "projects_folder": "/dev",
        });
        if let Some(v) = v {
            settings["control_transfers"] = v;
        }
        serde_json::from_value(settings).unwrap()
    };
    // From before the setting, and a value this version doesn't know.
    assert_eq!(read(None).control_transfers, ControlTransfers::On);
    let later = read(Some(serde_json::json!("OnlyPulls")));
    assert_eq!(later.control_transfers, ControlTransfers::On);
    let off = read(Some(serde_json::json!("Off")));
    assert_eq!(off.control_transfers, ControlTransfers::Off);
    let back = serde_json::to_value(&off).unwrap();
    assert_eq!(back["control_transfers"], "Off");
}

#[test]
fn the_remote_timeout_survives_a_restart_and_bad_values_fall_back_to_ten() {
    use serde_json::json;
    let base = json!({"id":uuid::Uuid::nil(),"name":"Desk","projects_folder":"/dev"});
    let read = |v| {
        serde_json::from_value::<InstanceSettings>(v)
            .unwrap()
            .remote_timeout
            .minutes()
    };
    assert_eq!(read(base.clone()), 10);
    for (value, want) in [
        (json!(0), 10),
        (json!(61), 10),
        (json!("5"), 10),
        (json!(1), 1),
        (json!(60), 60),
    ] {
        let mut v = base.clone();
        v["remote_timeout"] = value;
        let s: InstanceSettings = serde_json::from_value(v).unwrap();
        assert_eq!(read(serde_json::to_value(s).unwrap()), want);
    }
}
