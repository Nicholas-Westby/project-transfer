//! The still that GStreamer makes of a video, on a Linux desktop that has
//! it. As with GTK (`crate::gtk`), it is looked up as the app runs, so that
//! nothing needs it to build or to start.

use super::super::{Kind, Sort};
use super::{Late, longest};
use crate::gtk::Library;
use egui::{Color32, ColorImage};
use std::ffi::{CString, c_char, c_int, c_uint, c_void};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

/// GStreamer and its decoders are libraries, and run where they are loaded.
pub(super) const APART: bool = false;

/// How long it may take to find the first frame, and then the one that
/// shows, in billionths of a second.
const FIRST: u64 = 6_000_000_000;
const NEXT: u64 = 3_000_000_000;
/// As GStreamer counts them: what has stopped and what stands still, a time
/// for a place in a file, and to go to the nearest whole picture.
const STOPPED: c_int = 1;
const PAUSED: c_int = 3;
const TIME: c_int = 3;
const TO_WHOLE_PICTURE: c_int = 1 | 1 << 2;
/// What a change of state came to: it is done, or was going on when its time
/// was over.
const DONE: c_int = 1;
const GOES_ON: c_int = 2;
/// Nothing is made of a description it can't take whole.
const ALL_OR_NOTHING: c_int = 1;

/// Something of GStreamer's.
type Thing = *mut c_void;

macro_rules! calls {
    ($($name:ident: $symbol:literal = fn($($arg:ty),* $(; $more:tt)?) $(-> $out:ty)?;)*) => {
        /// What this takes of GStreamer and of GLib, which it is built on.
        struct Calls {
            $($name: unsafe extern "C" fn($($arg),* $(, $more)?) $(-> $out)?,)*
        }

        impl Calls {
            fn found(lib: &Library) -> Option<Calls> {
                // SAFETY: each is declared as the two libraries document
                // the function of that name.
                unsafe {
                    Some(Calls {
                        $($name: lib.function($symbol)?,)*
                    })
                }
            }
        }
    };
}

calls! {
    fork: c"gst_registry_fork_set_enabled" = fn(c_int);
    init: c"gst_init_check" = fn(*mut c_int, *mut c_void, *mut Thing) -> c_int;
    parse: c"gst_parse_launch_full" = fn(*const c_char, Thing, c_int, *mut Thing) -> Thing;
    factory: c"gst_element_factory_find" = fn(*const c_char) -> Thing;
    member: c"gst_bin_get_by_name" = fn(Thing, *const c_char) -> Thing;
    set: c"g_object_set" = fn(Thing, *const c_char; ...);
    get: c"g_object_get" = fn(Thing, *const c_char; ...);
    go: c"gst_element_set_state" = fn(Thing, c_int) -> c_int;
    wait: c"gst_element_get_state" = fn(Thing, *mut c_int, *mut c_int, u64) -> c_int;
    long: c"gst_element_query_duration" = fn(Thing, c_int, *mut i64) -> c_int;
    seek: c"gst_element_seek_simple" = fn(Thing, c_int, c_int, i64) -> c_int;
    buffer: c"gst_sample_get_buffer" = fn(Thing) -> Thing;
    caps: c"gst_sample_get_caps" = fn(Thing) -> Thing;
    first: c"gst_caps_get_structure" = fn(Thing, c_uint) -> Thing;
    number: c"gst_structure_get_int" = fn(Thing, *const c_char, *mut c_int) -> c_int;
    bytes: c"gst_buffer_get_size" = fn(Thing) -> usize;
    copy: c"gst_buffer_extract" = fn(Thing, usize, *mut c_void, usize) -> usize;
    drop_object: c"gst_object_unref" = fn(Thing);
    drop_sample: c"gst_mini_object_unref" = fn(Thing);
}

/// GStreamer, started, if it is there. It stays for as long as the app runs.
fn gstreamer() -> Option<&'static Calls> {
    static FOUND: OnceLock<Option<Calls>> = OnceLock::new();
    let found = FOUND.get_or_init(|| {
        let calls = Calls::found(&Library::open(c"libgstreamer-1.0.so.0")?)?;
        // SAFETY: nothing has used it before. It would start a program of
        // its own to look its plugins over, and does that itself instead.
        let started = unsafe {
            (calls.fork)(0);
            (calls.init)(null_mut(), null_mut(), null_mut())
        };
        (started != 0).then_some(calls)
    });
    found.as_ref()
}

/// Whether this computer has what makes stills of videos.
#[cfg(test)]
pub(super) fn is_here() -> bool {
    let has = |calls: &Calls, name: &std::ffi::CStr| {
        // SAFETY: the name ends in a zero, and what is found is let go of.
        unsafe {
            let found = (calls.factory)(name.as_ptr());
            if !found.is_null() {
                (calls.drop_object)(found);
            }
            !found.is_null()
        }
    };
    let parts = [
        c"decodebin",
        c"videoconvert",
        c"videoscale",
        c"avidemux",
        c"jpegdec",
    ];
    gstreamer().is_some_and(|calls| parts.iter().all(|part| has(calls, part)))
}

/// What goes from a file to a frame: started, and let go of when dropped.
struct Line {
    calls: &'static Calls,
    all: Thing,
}

impl Drop for Line {
    fn drop(&mut self) {
        // SAFETY: the one hold on it is this one. It has to stop first.
        unsafe {
            (self.calls.go)(self.all, STOPPED);
            (self.calls.drop_object)(self.all);
        }
    }
}

/// A frame with what is known of it.
struct Sample {
    calls: &'static Calls,
    all: Thing,
}

impl Drop for Sample {
    fn drop(&mut self) {
        // SAFETY: the one hold on it is this one.
        unsafe { (self.calls.drop_sample)(self.all) };
    }
}

/// Only videos. What a file is called is nothing to GStreamer, which goes by
/// what is in it.
pub(super) fn takes(_: &Path, kind: Kind) -> bool {
    kind.sort == Sort::Video
}

pub(super) fn made(path: &Path, sort: Sort) -> Result<Option<ColorImage>, Late> {
    let longest = longest(sort);
    let line = || {
        let path = CString::new(path.as_os_str().as_bytes()).ok()?;
        Line::open(gstreamer()?, &path, longest)
    };
    let Some(line) = line() else {
        return Ok(None);
    };
    match line.goes_in()? {
        true => Ok(line.shows().and_then(|sample| sample.pixels(longest))),
        false => Ok(None),
    }
}

impl Line {
    fn open(calls: &'static Calls, path: &CString, longest: u32) -> Option<Line> {
        // SAFETY: the name ends in a zero, and what is found is let go of.
        let turns = unsafe {
            let found = (calls.factory)(c"videoflip".as_ptr());
            if !found.is_null() {
                (calls.drop_object)(found);
            }
            !found.is_null()
        };
        // The right way up, whichever way its camera was held.
        let turn = if turns {
            "videoflip method=automatic ! "
        } else {
            ""
        };
        // The file's name isn't part of this, which would read it as more
        // than a name.
        let parts = format!(
            "filesrc name=from ! decodebin ! videoconvert ! {turn}videoscale ! \
             video/x-raw,format=RGBA,width=[1,{longest}],height=[1,{longest}],\
             pixel-aspect-ratio=1/1 ! fakesink name=to sync=false enable-last-sample=true"
        );
        let parts = CString::new(parts).ok()?;
        // SAFETY: ends in a zero, and it tells of no error where there is
        // nowhere to.
        let all = unsafe { (calls.parse)(parts.as_ptr(), null_mut(), ALL_OR_NOTHING, null_mut()) };
        if all.is_null() {
            return None;
        }
        let line = Line { calls, all };
        // SAFETY: what is found is let go of after its use. That property
        // is a string, which is copied, and the list of them ends in a null.
        unsafe {
            let from = (calls.member)(all, c"from".as_ptr());
            if from.is_null() {
                return None;
            }
            (calls.set)(from, c"location".as_ptr(), path.as_ptr(), null::<c_char>());
            (calls.drop_object)(from);
        }
        Some(line)
    }

    /// Goes to a frame a little way in, as many videos start in black, and
    /// stands there. Whether it could.
    fn goes_in(&self) -> Result<bool, Late> {
        let (calls, all) = (self.calls, self.all);
        let stands = |within| {
            // SAFETY: it lives, and there is nothing it is to write to.
            match unsafe { (calls.wait)(all, null_mut(), null_mut(), within) } {
                DONE => Ok(true),
                GOES_ON => Err(Late::Slow),
                _ => Ok(false),
            }
        };
        // SAFETY: it lives.
        unsafe { (calls.go)(all, PAUSED) };
        if !stands(FIRST)? {
            return Ok(false);
        }
        let mut long = 0;
        // SAFETY: it lives, and is told where to write how long it is.
        let is_known = unsafe { (calls.long)(all, TIME, &mut long) } != 0 && long > 0;
        let at = (long / 10).min(10_000_000_000);
        // One that can't be gone about in stays at its first frame.
        // SAFETY: it lives.
        if is_known && unsafe { (calls.seek)(all, TIME, TO_WHOLE_PICTURE, at) } != 0 {
            return stands(NEXT);
        }
        Ok(true)
    }

    /// The frame it stands at.
    fn shows(&self) -> Option<Sample> {
        let calls = self.calls;
        let mut sample: Thing = null_mut();
        // SAFETY: that property is such a thing, held for whoever asks, and
        // the list of them ends in a null.
        unsafe {
            let to = (calls.member)(self.all, c"to".as_ptr());
            if to.is_null() {
                return None;
            }
            (calls.get)(
                to,
                c"last-sample".as_ptr(),
                &raw mut sample,
                null::<c_char>(),
            );
            (calls.drop_object)(to);
        }
        (!sample.is_null()).then_some(Sample { calls, all: sample })
    }
}

impl Sample {
    fn pixels(&self, longest: u32) -> Option<ColorImage> {
        let calls = self.calls;
        let (mut wide, mut high) = (0, 0);
        // SAFETY: what these return belongs to the sample, which outlives
        // it, and each is told where to write a number.
        let (buffer, said) = unsafe {
            let caps = (calls.caps)(self.all);
            if caps.is_null() {
                return None;
            }
            let what = (calls.first)(caps, 0);
            let said = !what.is_null()
                && (calls.number)(what, c"width".as_ptr(), &mut wide) != 0
                && (calls.number)(what, c"height".as_ptr(), &mut high) != 0;
            ((calls.buffer)(self.all), said)
        };
        let most = longest as c_int;
        if !said || buffer.is_null() || !(1..=most).contains(&wide) || !(1..=most).contains(&high) {
            return None;
        }
        let (wide, high) = (wide as usize, high as usize);
        let mut bytes = vec![0u8; wide * high * 4];
        // SAFETY: it writes no more than there is room for.
        let read = unsafe {
            match (calls.bytes)(buffer) == bytes.len() {
                true => (calls.copy)(buffer, 0, bytes.as_mut_ptr().cast(), bytes.len()),
                false => 0,
            }
        };
        if read != bytes.len() {
            return None;
        }
        let color = |&[r, g, b, a]: &[u8; 4]| Color32::from_rgba_unmultiplied(r, g, b, a);
        let pixels = bytes.as_chunks().0.iter().map(color).collect();
        Some(ColorImage::new([wide, high], pixels))
    }
}
