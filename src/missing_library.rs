//! Saying what to install when Linux lacks a library the window needs. On
//! X11, winit loads libxkbcommon-x11 as the window opens and panics without
//! it. Desktops built on GTK, such as Xfce, don't need that library, so it
//! can be missing. So before the window, the app looks for the library
//! itself and, when it's missing, says what to install (`cant_open`). Every
//! `unsafe` the look takes lives in package.rs.

use std::ffi::OsString;

mod package;

const HEADLINE: &str = "Project Transfer can't open without libxkbcommon-x11";

/// Fails, once the person has been told what to install, when the window
/// would open on X11 and libxkbcommon-x11 doesn't load.
pub fn check() -> anyhow::Result<()> {
    if !cfg!(target_os = "linux")
        || !opens_on_x11(|name| std::env::var_os(name))
        || package::installed()
    {
        return Ok(());
    }
    let command = package::install_command();
    crate::cant_open::say(HEADLINE, &what_to_do(command), command);
    anyhow::bail!("the window could not open: libxkbcommon-x11 isn't installed")
}

/// Whether winit opens the window on X11, which it does when no Wayland
/// display is named and an X11 one is. An empty variable names none.
fn opens_on_x11(var: impl Fn(&str) -> Option<OsString>) -> bool {
    let named = |name| var(name).is_some_and(|v| !v.is_empty());
    !named("WAYLAND_DISPLAY") && !named("WAYLAND_SOCKET") && named("DISPLAY")
}

/// What the dialog says under its headline. A command goes on a line of
/// its own, to copy.
fn what_to_do(command: Option<&str>) -> String {
    let fix = match command {
        Some(command) => format!(
            "To install it, run this command in a terminal, then open Project Transfer \
             again:\n\n{command}"
        ),
        None => "Install libxkbcommon-x11 with your package manager, then open Project \
                 Transfer again."
            .to_string(),
    };
    format!("Its window needs this library, which isn't installed. {fix}")
}

#[cfg(test)]
#[path = "missing_library_tests.rs"]
mod tests;
