use super::*;

fn env(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let vars: Vec<(String, OsString)> = vars
        .iter()
        .map(|(k, v)| (k.to_string(), v.into()))
        .collect();
    move |name| vars.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone())
}

#[test]
fn the_window_opens_on_x11_only_when_no_wayland_display_is_named() {
    let x11 = |vars: &[(&str, &str)]| opens_on_x11(env(vars));
    assert!(x11(&[("DISPLAY", ":10.0")]));
    assert!(x11(&[("DISPLAY", ":0"), ("WAYLAND_DISPLAY", "")]));
    assert!(!x11(&[("DISPLAY", ":0"), ("WAYLAND_DISPLAY", "wayland-0")]));
    assert!(!x11(&[("DISPLAY", ":0"), ("WAYLAND_SOCKET", "3")]));
    // No display at all: winit says so itself, as the window's error.
    assert!(!x11(&[("DISPLAY", "")]));
    assert!(!x11(&[]));
}

#[test]
fn the_advice_says_what_is_missing_and_how_to_get_it() {
    let command = "sudo apt install libxkbcommon-x11-0";
    let detail = what_to_do(Some(command));
    assert!(detail.starts_with("Its window needs this library, which isn't installed."));
    // On a line of its own, to select and copy.
    assert!(
        detail.ends_with(&format!("again:\n\n{command}")),
        "{detail}"
    );
    let unknown = what_to_do(None);
    assert!(unknown.contains("Install libxkbcommon-x11 with your package manager"));
    assert!(
        unknown.ends_with("then open Project Transfer again."),
        "{unknown}"
    );
}
