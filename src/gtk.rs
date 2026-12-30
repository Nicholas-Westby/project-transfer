//! GTK 3, looked up as the app runs rather than linked, so building needs no
//! GTK and the app runs without it. Desktops built on GTK, such as Xfce,
//! have it, and can lack what the app otherwise counts on: what the window
//! needs to open, which GTK's dialog then says (dialog.rs), and the portal
//! that shows file choosers (folder.rs). Every `unsafe` GTK takes lives in
//! those files and this one.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::null_mut;

pub(crate) mod dialog;
pub(crate) mod folder;

/// A library loaded as the app runs: GTK, the GIO it is built on, or
/// GStreamer (`pictures::still`).
pub(crate) struct Library(*mut c_void);

impl Library {
    /// GTK 3 and, through it, GDK, GIO and GLib, if it's installed. Loading
    /// it again finds the copy already loaded, which stays: once started,
    /// GTK can't be unloaded.
    pub(crate) fn gtk() -> Option<Library> {
        Library::open(c"libgtk-3.so.0")
    }

    /// GIO and GLib alone, enough to ask D-Bus.
    pub(crate) fn gio() -> Option<Library> {
        Library::open(c"libgio-2.0.so.0")
    }

    pub(crate) fn open(name: &CStr) -> Option<Library> {
        // SAFETY: loading runs only the library's own initializers. GTK's
        // modules expect its names to be visible to them, hence global.
        let lib = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL) };
        (!lib.is_null()).then_some(Library(lib))
    }

    /// The function `name` in this library or the ones it loaded, as `F`.
    ///
    /// # Safety
    /// `F` must be an `unsafe extern "C" fn` with the function's signature.
    pub(crate) unsafe fn function<F: Copy>(&self, name: &CStr) -> Option<F> {
        const { assert!(size_of::<F>() == size_of::<*mut c_void>()) };
        // SAFETY: the handle came from dlopen and `name` is a C string.
        let found = unsafe { libc::dlsym(self.0, name.as_ptr()) };
        // SAFETY: the caller vouches for `F`, a pointer's size as checked.
        (!found.is_null()).then(|| unsafe { std::mem::transmute_copy::<*mut c_void, F>(&found) })
    }
}

/// Starts GTK on this thread, its windows named as the app's own are, so
/// that a taskbar shows them with the app and its launcher. False when GTK
/// is missing or can't reach the display.
///
/// # Safety
/// No other thread may use GTK from then on.
pub(crate) unsafe fn start() -> bool {
    type Call = unsafe extern "C" fn();
    type SetName = unsafe extern "C" fn(*const c_char);
    type InitCheck = unsafe extern "C" fn(*mut c_int, *mut c_void) -> c_int;
    let Some(lib) = Library::gtk() else {
        return false;
    };
    // SAFETY: each type is the signature GLib, GDK and GTK document for the
    // function named.
    let functions = unsafe {
        (
            lib.function::<Call>(c"gtk_disable_setlocale"),
            lib.function::<SetName>(c"g_set_prgname"),
            lib.function::<InitCheck>(c"gtk_init_check"),
            lib.function::<SetName>(c"gdk_set_program_class"),
        )
    };
    let (Some(disable_setlocale), Some(set_prgname), Some(init_check), Some(set_program_class)) =
        functions
    else {
        return false;
    };
    // SAFETY: a C string that outlives the calls, and no arguments for GTK
    // to parse.
    unsafe {
        // GTK would set every locale category from the environment, for the
        // whole process while other threads run, and system messages such as
        // file errors would then come in the person's language. The app's
        // are English.
        disable_setlocale();
        // The two halves of the X11 window class, as winit and the launcher
        // give them. Starting, GDK sets the second to the first capitalized.
        set_prgname(c"project-transfer".as_ptr());
        let started = init_check(null_mut(), null_mut()) != 0;
        set_program_class(c"project-transfer".as_ptr());
        // Starting, GDK also takes over Xlib's error handler, one for the
        // whole process, and drops errors on displays it didn't open, such
        // as winit's. winit then hears of no X errors: it can't log them,
        // and no longer panics over the few it would.
        started
    }
}
