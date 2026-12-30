//! The still that Windows makes of a file: what its thumbnails are made
//! with. A process of the system's own reads the file, so one made to break
//! a decoder doesn't break this app, and no copy stays in the system's
//! store of thumbnails, as of a file that came with a run.

#[path = "windows_bitmap.rs"]
mod bitmap;

use super::super::{Kind, Sort};
use super::{Late, longest};
use crate::naming::windows_problem;
use bitmap::{Bitmap, pixels};
use egui::ColorImage;
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt as _;
use std::path::{Component, Path, Prefix};
use std::ptr::{NonNull, null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Graphics::Gdi::HBITMAP;
use windows_sys::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoUninitialize,
};
use windows_sys::Win32::UI::Shell::{
    LocalThumbnailCache, SHCreateItemFromParsingName, WTS_ALPHATYPE, WTS_CACHEFLAGS,
    WTS_E_EXTRACTIONPENDING, WTS_E_EXTRACTIONTIMEDOUT, WTS_EXTRACTDONOTCACHE, WTS_FLAGS,
    WTS_REQUIRESURROGATE, WTS_THUMBNAILID, WTSAT_ARGB,
};
use windows_sys::core::{GUID, HRESULT};

/// `IShellItem` and `IThumbnailCache`, which `windows-sys` leaves out as it
/// does every such interface.
const ITEM: GUID = GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe);
const CACHE: GUID = GUID::from_u128(0xf676c15d_596a_4ce2_8234_33996f445db1);

/// `WTS_REQUIRESURROGATE` below sees to it.
pub(super) const APART: bool = true;

/// What the system answers when it didn't get to a file, which says nothing
/// of the file: another try may do. That it has no surrogate isn't one of
/// these: it is what it says at once of each name that nothing here makes
/// thumbnails for, such as a PDF's where no program for them is installed.
const NOT_YET: [HRESULT; 2] = [WTS_E_EXTRACTIONPENDING, WTS_E_EXTRACTIONTIMEDOUT];
/// More than the system takes to say that it can't read a file, which is
/// less than half a second. While the computer is busy its process gets no
/// time and it gives up after many, but in the same words.
const SURE: Duration = Duration::from_secs(3);

/// What each of them starts with, in the order the system calls for.
#[repr(C)]
struct Unknown {
    query: usize,
    add: usize,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

type GetThumbnail = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    u32,
    WTS_FLAGS,
    *mut *mut c_void,
    *mut WTS_CACHEFLAGS,
    *mut WTS_THUMBNAILID,
) -> HRESULT;

/// `IThumbnailCache`, as far as it is called.
#[repr(C)]
struct Thumbnails {
    base: Unknown,
    get: GetThumbnail,
}

/// `ISharedBitmap`: what that hands out.
#[repr(C)]
struct Shared {
    base: Unknown,
    bitmap: usize,
    size: usize,
    format: unsafe extern "system" fn(*mut c_void, *mut WTS_ALPHATYPE) -> HRESULT,
    init: usize,
    detach: unsafe extern "system" fn(*mut c_void, *mut HBITMAP) -> HRESULT,
}

/// One such object, let go of as it is dropped.
struct Object(NonNull<c_void>);

impl Object {
    /// The one that `make` hands out, or what it says of having none.
    fn made(make: impl FnOnce(*mut *mut c_void) -> HRESULT) -> Result<Object, HRESULT> {
        let mut object = null_mut();
        let done = make(&mut object);
        let object = NonNull::new(object).map(Object);
        object.filter(|_| done >= 0).ok_or(done)
    }

    fn at(&self) -> *mut c_void {
        self.0.as_ptr()
    }

    /// What can be asked of it.
    ///
    /// # Safety
    /// `T` must be how the interface it was asked for as is laid out.
    unsafe fn calls<T>(&self) -> &T {
        // SAFETY: such an object starts with where its functions are, which
        // stay for as long as it does.
        unsafe { &**self.at().cast::<*const T>() }
    }
}

impl Drop for Object {
    fn drop(&mut self) {
        // SAFETY: every interface starts as `Unknown` does, and this was the
        // one hold on it.
        unsafe { (self.calls::<Unknown>().release)(self.at()) };
    }
}

/// This thread may use such objects until it is dropped.
struct Apartment;

impl Apartment {
    fn enter() -> Option<Apartment> {
        let how = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
        // SAFETY: the thread is this module's own, and leaves again below.
        let entered = unsafe { CoInitializeEx(null(), how as u32) };
        (entered >= 0).then_some(Apartment)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: undoes the one that worked.
        unsafe { CoUninitialize() };
    }
}

/// The shell picks by a file's name what reads it, and that could be more
/// than a decoder: what reads a link goes to the server it names, for one.
pub(super) fn takes(path: &Path, kind: Kind) -> bool {
    kind.is_in_the_name_of(path)
}

pub(super) fn made(path: &Path, sort: Sort) -> Result<Option<ColorImage>, Late> {
    let Some(name) = plain(path) else {
        return Ok(None);
    };
    // Dropped after what is made in it.
    let Some(_apartment) = Apartment::enter() else {
        return Ok(None);
    };
    let began = Instant::now();
    match thumbnail(&name, longest(sort)) {
        Ok(image) => Ok(image),
        Err(why) if NOT_YET.contains(&why) || began.elapsed() > SURE => Err(Late::Slow),
        Err(_) => Ok(None),
    }
}

/// The file called `name`, which ends in a zero, with no side longer than
/// `longest`, or what the system says of having none.
fn thumbnail(name: &[u16], longest: u32) -> Result<Option<ColorImage>, HRESULT> {
    // SAFETY: the name ends in a zero, and each id is that of what the
    // object is used as below.
    let item = Object::made(|to| unsafe {
        SHCreateItemFromParsingName(name.as_ptr(), null_mut(), &ITEM, to)
    })?;
    // SAFETY: as above.
    let thumbnails = Object::made(|to| unsafe {
        let class = &LocalThumbnailCache;
        CoCreateInstance(class, null_mut(), CLSCTX_INPROC_SERVER, &CACHE, to)
    })?;
    let how = WTS_EXTRACTDONOTCACHE | WTS_REQUIRESURROGATE;
    let (mut from, mut id) = (0, WTS_THUMBNAILID::default());
    // SAFETY: both objects are alive, and it writes to nothing else.
    let shared = Object::made(|to| unsafe {
        let get = thumbnails.calls::<Thumbnails>().get;
        get(
            thumbnails.at(),
            item.at(),
            longest,
            how,
            to,
            &mut from,
            &mut id,
        )
    })?;
    let mut alpha = 0;
    let mut bitmap: HBITMAP = null_mut();
    // SAFETY: what the call before hands out is laid out as `Shared`. The
    // bitmap is this module's to drop once it is detached.
    let taken = unsafe {
        let calls = shared.calls::<Shared>();
        (calls.format)(shared.at(), &mut alpha);
        (calls.detach)(shared.at(), &mut bitmap)
    };
    if taken < 0 || bitmap.is_null() {
        return Err(taken);
    }
    let pixels = pixels(&Bitmap(bitmap), alpha == WTSAT_ARGB, 2 * longest as i32);
    Ok(pixels)
}

/// `path` as the shell reads one, which knows none that start with `\\?\`,
/// and a zero after it. None where it would read another file by that: it
/// takes the dots and spaces off the end of a name, and some names for
/// devices.
fn plain(path: &Path) -> Option<Vec<u16>> {
    let mut parts = path.components();
    let Component::Prefix(start) = parts.next()? else {
        return None;
    };
    let mut name: Vec<u16> = match start.kind() {
        Prefix::Disk(disk) | Prefix::VerbatimDisk(disk) => vec![disk.into(), b':'.into()],
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
            let parts = [r"\\".as_ref(), server, r"\".as_ref(), share];
            parts.iter().flat_map(|part| part.encode_wide()).collect()
        }
        _ => return None,
    };
    if parts.next() != Some(Component::RootDir) {
        return None;
    }
    for part in parts {
        let Component::Normal(part) = part else {
            return None;
        };
        if windows_problem(&part.to_string_lossy()).is_some() {
            return None;
        }
        name.push(b'\\'.into());
        name.extend(part.encode_wide());
    }
    name.push(0);
    Some(name)
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
