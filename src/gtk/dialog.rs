//! A GTK 3 message dialog, for when the app's own window can't open
//! (`cant_open`).

use super::Library;
use std::ffi::{CString, c_char, c_int, c_void};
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
    /// GTK 3, if it's installed.
    fn load() -> Option<Gtk> {
        let lib = Library::gtk()?;
        // SAFETY: each field's type is the signature of the function
        // named, from GTK or the GDK and GLib it loads with.
        unsafe {
            Some(Gtk {
                message_dialog_new: lib.function(c"gtk_message_dialog_new")?,
                format_secondary_text: lib.function(c"gtk_message_dialog_format_secondary_text")?,
                set_title: lib.function(c"gtk_window_set_title")?,
                set_icon_name: lib.function(c"gtk_window_set_icon_name")?,
                add_button: lib.function(c"gtk_dialog_add_button")?,
                run: lib.function(c"gtk_dialog_run")?,
                destroy: lib.function(c"gtk_widget_destroy")?,
                set_label: lib.function(c"gtk_button_set_label")?,
                intern_atom: lib.function(c"gdk_atom_intern_static_string")?,
                clipboard_get: lib.function(c"gtk_clipboard_get")?,
                clipboard_set_text: lib.function(c"gtk_clipboard_set_text")?,
                clipboard_store: lib.function(c"gtk_clipboard_store")?,
            })
        }
    }
}

/// Shows the dialog until it's closed. False when GTK is missing or
/// can't reach the display, so nothing showed.
pub(crate) fn show(headline: &str, detail: &str, command: Option<&str>) -> bool {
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
        if !super::start() {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A misspelt name would leave the person with no dialog at all.
    #[test]
    fn every_function_the_dialog_calls_is_found_where_gtk_is() {
        if Library::gtk().is_none() {
            eprintln!("skipped: GTK 3 isn't installed");
            return;
        }
        assert!(Gtk::load().is_some());
    }
}
