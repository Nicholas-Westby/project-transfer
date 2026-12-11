//! GTK's own folder and file chooser, for desktops whose portal shows
//! none. rfd asks the desktop's portal for a file chooser, which GNOME and
//! KDE bring and a plain Xfce doesn't. rfd then tries zenity, which such a
//! desktop needn't have either, and nothing opens.

use super::Library;
use std::ffi::{CStr, CString, OsStr, c_char, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

type Object = *mut c_void;

/// `g_dbus_connection_call_sync`: connection, bus name, object path,
/// interface, method, arguments, reply type, flags, timeout, cancellable
/// and error.
type CallSync = unsafe extern "C" fn(
    Object,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
    Object,
    Object,
    c_int,
    c_int,
    Object,
    *mut Object,
) -> Object;

// From GIO's headers.
const SESSION_BUS: c_int = 2;
const NO_FLAGS: c_int = 0;
// From GTK 3's.
const OPEN: c_int = 0;
const SELECT_FOLDER: c_int = 2;
const RESPONSE_ACCEPT: c_int = -3;
const RESPONSE_CANCEL: c_int = -6;

/// How long the portal has to answer, in milliseconds. One installed but
/// stuck starting would otherwise hold the window for D-Bus's 25 seconds,
/// where GTK's chooser can serve instead.
const PORTAL_TIMEOUT: c_int = 3000;

/// What GTK's chooser answered when no portal shows file choosers: the
/// folder chosen, or None when it was cancelled. None when a portal does,
/// for rfd to ask, or when GTK can't show its chooser either.
pub(crate) fn choose_without_portal(title: &str) -> Option<Option<PathBuf>> {
    let gtk = without_portal()?;
    let title = CString::new(title).unwrap_or_default();
    // SAFETY: GTK started on this thread (`without_portal`).
    let chosen = unsafe { gtk.choose(&title, SELECT_FOLDER, false) };
    Some(chosen.into_iter().next())
}

/// The same for files, one or `many`: those chosen, none when it was
/// cancelled.
pub(crate) fn choose_files_without_portal(title: &str, many: bool) -> Option<Vec<PathBuf>> {
    let gtk = without_portal()?;
    let title = CString::new(title).unwrap_or_default();
    // SAFETY: GTK started on this thread (`without_portal`).
    Some(unsafe { gtk.choose(&title, OPEN, many) })
}

/// GTK, started on this thread, when no portal shows file choosers.
fn without_portal() -> Option<&'static Gtk> {
    static GIO: OnceLock<Option<Gio>> = OnceLock::new();
    static GTK: OnceLock<Option<Gtk>> = OnceLock::new();
    static STARTED: OnceLock<bool> = OnceLock::new();
    // GNOME and KDE have a portal, so GTK is loaded only once none answers.
    if GIO.get_or_init(Gio::load).as_ref()?.portal_chooses_files() {
        return None;
    }
    let gtk = GTK.get_or_init(Gtk::load).as_ref()?;
    // SAFETY: pickers run on the window's thread, which so becomes GTK's.
    if !*STARTED.get_or_init(|| unsafe { super::start() }) {
        tracing::warn!("no portal shows file choosers, and GTK can't reach the display");
        return None;
    }
    Some(gtk)
}

/// GLib's singly linked list, which hands back the files chosen.
#[repr(C)]
struct List {
    data: *mut c_void,
    next: *mut List,
}

/// The functions that ask the portal, with the C signatures GIO and GLib
/// document for them.
struct Gio {
    bus_get_sync: unsafe extern "C" fn(c_int, Object, *mut Object) -> Object,
    variant_new: unsafe extern "C" fn(*const c_char, ...) -> Object,
    call_sync: CallSync,
    variant_unref: unsafe extern "C" fn(Object),
    object_unref: unsafe extern "C" fn(Object),
}

impl Gio {
    fn load() -> Option<Gio> {
        let lib = Library::gio()?;
        // SAFETY: each field's type is the signature of the function named.
        unsafe {
            Some(Gio {
                bus_get_sync: lib.function(c"g_bus_get_sync")?,
                variant_new: lib.function(c"g_variant_new")?,
                call_sync: lib.function(c"g_dbus_connection_call_sync")?,
                variant_unref: lib.function(c"g_variant_unref")?,
                object_unref: lib.function(c"g_object_unref")?,
            })
        }
    }

    /// Whether the desktop's portal shows file choosers: whether it runs,
    /// or starts when asked, with the interface for them.
    fn portal_chooses_files(&self) -> bool {
        // SAFETY: C strings that outlive each call, a "(ss)" format taking
        // exactly two strings, arguments the call takes over as they're
        // floating, and no error asked back.
        unsafe {
            let bus = (self.bus_get_sync)(SESSION_BUS, null_mut(), null_mut());
            if bus.is_null() {
                return false;
            }
            let args = (self.variant_new)(
                c"(ss)".as_ptr(),
                c"org.freedesktop.portal.FileChooser".as_ptr(),
                c"version".as_ptr(),
            );
            let version = (self.call_sync)(
                bus,
                c"org.freedesktop.portal.Desktop".as_ptr(),
                c"/org/freedesktop/portal/desktop".as_ptr(),
                c"org.freedesktop.DBus.Properties".as_ptr(),
                c"Get".as_ptr(),
                args,
                null_mut(),
                NO_FLAGS,
                PORTAL_TIMEOUT,
                null_mut(),
                null_mut(),
            );
            (self.object_unref)(bus);
            if version.is_null() {
                return false;
            }
            (self.variant_unref)(version);
            true
        }
    }
}

/// The functions the chooser calls, with the C signatures GTK 3, GDK and
/// GLib document for them.
struct Gtk {
    chooser_new: unsafe extern "C" fn(*const c_char, Object, c_int, *const c_char, ...) -> Object,
    set_icon_name: unsafe extern "C" fn(Object, *const c_char),
    run: unsafe extern "C" fn(Object) -> c_int,
    select_multiple: unsafe extern "C" fn(Object, c_int),
    filenames: unsafe extern "C" fn(Object) -> *mut List,
    free_list: unsafe extern "C" fn(*mut List),
    free: unsafe extern "C" fn(*mut c_void),
    destroy: unsafe extern "C" fn(Object),
    events_pending: unsafe extern "C" fn() -> c_int,
    main_iteration: unsafe extern "C" fn() -> c_int,
    flush: unsafe extern "C" fn(),
}

impl Gtk {
    fn load() -> Option<Gtk> {
        let lib = Library::gtk()?;
        // SAFETY: each field's type is the signature of the function named,
        // from GTK or the GDK and GLib it loads with.
        unsafe {
            Some(Gtk {
                chooser_new: lib.function(c"gtk_file_chooser_dialog_new")?,
                set_icon_name: lib.function(c"gtk_window_set_icon_name")?,
                run: lib.function(c"gtk_dialog_run")?,
                select_multiple: lib.function(c"gtk_file_chooser_set_select_multiple")?,
                filenames: lib.function(c"gtk_file_chooser_get_filenames")?,
                free_list: lib.function(c"g_slist_free")?,
                free: lib.function(c"g_free")?,
                destroy: lib.function(c"gtk_widget_destroy")?,
                events_pending: lib.function(c"gtk_events_pending")?,
                main_iteration: lib.function(c"gtk_main_iteration")?,
                flush: lib.function(c"gdk_flush")?,
            })
        }
    }

    /// Shows the chooser for `action` until it's closed: what was chosen,
    /// one or `many`, and nothing when it was cancelled.
    ///
    /// # Safety
    /// GTK must have started on this thread.
    unsafe fn choose(&self, title: &CStr, action: c_int, many: bool) -> Vec<PathBuf> {
        // SAFETY: C strings that outlive each call, buttons given as label
        // and response pairs ending in NULL, widgets GTK made, and a list
        // GTK hands over, whose names and links are each freed once.
        unsafe {
            let dialog = (self.chooser_new)(
                title.as_ptr(),
                null_mut(),
                action,
                c"Cancel".as_ptr(),
                RESPONSE_CANCEL,
                c"Choose".as_ptr(),
                RESPONSE_ACCEPT,
                null::<c_char>(),
            );
            (self.set_icon_name)(dialog, c"project-transfer".as_ptr());
            (self.select_multiple)(dialog, c_int::from(many));
            let mut chosen = Vec::new();
            if (self.run)(dialog) == RESPONSE_ACCEPT {
                // Each in the file system's own encoding; a place that
                // isn't on a local disk has none.
                let list = (self.filenames)(dialog);
                let mut link = list;
                while !link.is_null() {
                    let name = (*link).data.cast::<c_char>();
                    if !name.is_null() {
                        let bytes = CStr::from_ptr(name).to_bytes();
                        chosen.push(PathBuf::from(OsStr::from_bytes(bytes)));
                        (self.free)(name.cast());
                    }
                    link = (*link).next;
                }
                (self.free_list)(list);
            }
            (self.destroy)(dialog);
            // Nothing else runs GTK's loop: let it finish with the window,
            // then send its removal to the display.
            while (self.events_pending)() != 0 {
                (self.main_iteration)();
            }
            (self.flush)();
            chosen
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A misspelt name would leave every picker to rfd without a word.
    #[test]
    fn every_function_the_chooser_calls_is_found_where_gtk_is() {
        if Library::gtk().is_none() {
            eprintln!("skipped: GTK 3 isn't installed");
            return;
        }
        assert!(Gio::load().is_some());
        assert!(Gtk::load().is_some());
    }
}
