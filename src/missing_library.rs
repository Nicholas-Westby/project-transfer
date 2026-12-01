//! Saying what to install when Linux lacks a library the window needs. On
//! X11, winit loads libxkbcommon-x11 as the window opens and panics without
//! it. Desktops built on GTK, such as Xfce, don't need that library, so it
//! can be missing, and a launcher shows the panic nowhere: the app just
//! seems not to open. So before the window, the app looks for the library
//! itself and, when it's missing, says what to install in the log and in a
//! GTK dialog, as those desktops have GTK. GTK is looked up as the app
//! runs, not linked, so building needs no GTK and the app runs without it.
//! Every `unsafe` this takes lives in this file and in package.rs.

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
    let detail = what_to_do(command);
    tracing::error!("{HEADLINE}. {}", detail.replace("\n\n", " "));
    if !show_dialog(HEADLINE, &detail, command) {
        tracing::warn!("no dialog could say so: GTK 3 is missing or couldn't reach the display");
    }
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

#[cfg(target_os = "linux")]
fn show_dialog(headline: &str, detail: &str, command: Option<&str>) -> bool {
    gtk::show(headline, detail, command)
}

#[cfg(not(target_os = "linux"))]
fn show_dialog(_headline: &str, _detail: &str, _command: Option<&str>) -> bool {
    false
}

/// A GTK 3 message dialog: the one window that can still open.
#[cfg(target_os = "linux")]
mod gtk {
    use std::ffi::{CStr, CString, c_char, c_int, c_void};
    use std::ptr::null_mut;

    type Object = *mut c_void;

    // From GTK 3's headers.
    const MODAL: c_int = 1;
    const MESSAGE_ERROR: c_int = 3;
    const BUTTONS_NONE: c_int = 0;
    const RESPONSE_CLOSE: c_int = -7;
    /// GTK's own responses are negative.
    const RESPONSE_COPY: c_int = 1;

    /// The functions the dialog calls, with the C signatures GTK 3, GDK 3
    /// and GLib document for them.
    struct Gtk {
        set_prgname: unsafe extern "C" fn(*const c_char),
        init_check: unsafe extern "C" fn(*mut c_int, *mut c_void) -> c_int,
        message_dialog_new:
            unsafe extern "C" fn(Object, c_int, c_int, c_int, *const c_char, ...) -> Object,
        format_secondary_text: unsafe extern "C" fn(Object, *const c_char, ...),
        set_title: unsafe extern "C" fn(Object, *const c_char),
        set_icon_name: unsafe extern "C" fn(Object, *const c_char),
        add_button: unsafe extern "C" fn(Object, *const c_char, c_int) -> Object,
        run: unsafe extern "C" fn(Object) -> c_int,
        destroy: unsafe extern "C" fn(Object),
        set_label: unsafe extern "C" fn(Object, *const c_char),
        intern_atom: unsafe extern "C" fn(*const c_char) -> Object,
        clipboard_get: unsafe extern "C" fn(Object) -> Object,
        clipboard_set_text: unsafe extern "C" fn(Object, *const c_char, c_int),
        clipboard_store: unsafe extern "C" fn(Object),
    }

    impl Gtk {
        /// GTK 3, if it's installed. It stays loaded: once started, GTK
        /// can't be unloaded.
        fn load() -> Option<Gtk> {
            // SAFETY: loading runs only GTK's own initializers. GTK's
            // modules expect its names to be visible to them, hence global.
            let lib = unsafe {
                libc::dlopen(
                    c"libgtk-3.so.0".as_ptr(),
                    libc::RTLD_NOW | libc::RTLD_GLOBAL,
                )
            };
            if lib.is_null() {
                return None;
            }
            // SAFETY: each field's type is the signature of the function
            // named, from GTK or the GDK and GLib it loads with.
            unsafe {
                Some(Gtk {
                    set_prgname: function(lib, c"g_set_prgname")?,
                    init_check: function(lib, c"gtk_init_check")?,
                    message_dialog_new: function(lib, c"gtk_message_dialog_new")?,
                    format_secondary_text: function(
                        lib,
                        c"gtk_message_dialog_format_secondary_text",
                    )?,
                    set_title: function(lib, c"gtk_window_set_title")?,
                    set_icon_name: function(lib, c"gtk_window_set_icon_name")?,
                    add_button: function(lib, c"gtk_dialog_add_button")?,
                    run: function(lib, c"gtk_dialog_run")?,
                    destroy: function(lib, c"gtk_widget_destroy")?,
                    set_label: function(lib, c"gtk_button_set_label")?,
                    intern_atom: function(lib, c"gdk_atom_intern_static_string")?,
                    clipboard_get: function(lib, c"gtk_clipboard_get")?,
                    clipboard_set_text: function(lib, c"gtk_clipboard_set_text")?,
                    clipboard_store: function(lib, c"gtk_clipboard_store")?,
                })
            }
        }
    }

    /// The function `name` in `lib` or the libraries it loaded, as `F`.
    ///
    /// # Safety
    /// `F` must be an `unsafe extern "C" fn` with the function's signature.
    unsafe fn function<F: Copy>(lib: *mut c_void, name: &CStr) -> Option<F> {
        const { assert!(size_of::<F>() == size_of::<*mut c_void>()) };
        // SAFETY: `lib` came from dlopen and `name` is a C string.
        let found = unsafe { libc::dlsym(lib, name.as_ptr()) };
        // SAFETY: the caller vouches for `F`, a pointer's size as checked.
        (!found.is_null()).then(|| unsafe { std::mem::transmute_copy::<*mut c_void, F>(&found) })
    }

    /// Shows the dialog until it's closed. False when GTK is missing or
    /// can't reach the display, so nothing showed.
    pub(super) fn show(headline: &str, detail: &str, command: Option<&str>) -> bool {
        let (Ok(headline), Ok(detail)) = (CString::new(headline), CString::new(detail)) else {
            return false;
        };
        let command = command.and_then(|c| CString::new(c).ok());
        let Some(gtk) = Gtk::load() else {
            return false;
        };
        // SAFETY: GTK is called from this thread only, with strings that
        // outlive each call, "%s" formats taking exactly one string, and
        // widgets GTK made.
        unsafe {
            // So that the dialog's window class matches the launcher's.
            (gtk.set_prgname)(c"project-transfer".as_ptr());
            if (gtk.init_check)(null_mut(), null_mut()) == 0 {
                return false;
            }
            let dialog = (gtk.message_dialog_new)(
                null_mut(),
                MODAL,
                MESSAGE_ERROR,
                BUTTONS_NONE,
                c"%s".as_ptr(),
                headline.as_ptr(),
            );
            (gtk.format_secondary_text)(dialog, c"%s".as_ptr(), detail.as_ptr());
            (gtk.set_title)(dialog, c"Project Transfer".as_ptr());
            (gtk.set_icon_name)(dialog, c"project-transfer".as_ptr());
            let copy = match &command {
                Some(_) => (gtk.add_button)(dialog, c"Copy command".as_ptr(), RESPONSE_COPY),
                None => null_mut(),
            };
            (gtk.add_button)(dialog, c"Close".as_ptr(), RESPONSE_CLOSE);
            let clipboard = (gtk.clipboard_get)((gtk.intern_atom)(c"CLIPBOARD".as_ptr()));
            let mut copied = false;
            while (gtk.run)(dialog) == RESPONSE_COPY {
                if let Some(command) = &command {
                    (gtk.clipboard_set_text)(clipboard, command.as_ptr(), -1);
                    (gtk.set_label)(copy, c"Copy again".as_ptr());
                    copied = true;
                }
            }
            (gtk.destroy)(dialog);
            // X11 keeps a copy only while the app that made it runs, unless
            // a clipboard manager takes it over, which this asks for.
            if copied {
                (gtk.clipboard_store)(clipboard);
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "missing_library_tests.rs"]
mod tests;
