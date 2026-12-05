//! Files opened from the Finder. macOS hands them to the app's delegate, which the
//! window library owns and doesn't pass them on from, so Fireside adds that one method
//! to it. Only the Objective-C runtime is needed.

use std::ffi::{CStr, c_char, c_void};
use std::io::Write;
use std::sync::Mutex;

type Id = *mut c_void;
type Sel = *const c_void;

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Sel;
    fn class_addMethod(class: Id, name: Sel, imp: *const c_void, types: *const c_char) -> u8;
    fn objc_msgSend();
}

static OPENED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static WAKE: Mutex<Option<Box<dyn Fn() + Send>>> = Mutex::new(None);

// `objc_msgSend` is called through a pointer typed for each message's arguments.
// None of these return structures, so the same entry point serves both kinds of Mac.

unsafe fn get(object: Id, message: &CStr) -> Id {
    unsafe {
        let send: unsafe extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
        send(object, sel_registerName(message.as_ptr()))
    }
}

unsafe fn set(object: Id, message: &CStr, value: Id) {
    unsafe {
        let send: unsafe extern "C" fn(Id, Sel, Id) = std::mem::transmute(objc_msgSend as *const c_void);
        send(object, sel_registerName(message.as_ptr()), value);
    }
}

unsafe fn count(array: Id) -> usize {
    unsafe {
        let send: unsafe extern "C" fn(Id, Sel) -> usize = std::mem::transmute(objc_msgSend as *const c_void);
        send(array, sel_registerName(c"count".as_ptr()))
    }
}

unsafe fn item(array: Id, at: usize) -> Id {
    unsafe {
        let send: unsafe extern "C" fn(Id, Sel, usize) -> Id =
            std::mem::transmute(objc_msgSend as *const c_void);
        send(array, sel_registerName(c"objectAtIndex:".as_ptr()), at)
    }
}

/// A file's path, or the whole address for anything else.
unsafe fn location(url: Id) -> Option<String> {
    unsafe {
        // `BOOL` is one byte on both kinds of Mac.
        let is_file: unsafe extern "C" fn(Id, Sel) -> u8 = std::mem::transmute(objc_msgSend as *const c_void);
        let file = is_file(url, sel_registerName(c"isFileURL".as_ptr())) != 0;
        let text = get(url, if file { c"path" } else { c"absoluteString" });
        if text.is_null() {
            return None;
        }
        let bytes = get(text, c"UTF8String") as *const c_char;
        (!bytes.is_null()).then(|| CStr::from_ptr(bytes).to_string_lossy().into_owned())
    }
}

/// `-application:openURLs:`
unsafe extern "C" fn open_urls(_delegate: Id, _cmd: Sel, _app: Id, urls: Id) {
    // SAFETY: AppKit passes an array of URLs.
    let found: Vec<String> = unsafe { (0..count(urls)).filter_map(|i| location(item(urls, i))).collect() };
    if found.is_empty() {
        return;
    }
    // For the build check: a record of what arrived.
    if let Some(log) = std::env::var_os("FIRESIDE_OPENED_LOG")
        && let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(log)
    {
        for one in &found {
            let _ = writeln!(file, "{one}");
        }
    }
    OPENED.lock().unwrap_or_else(|e| e.into_inner()).extend(found);
    if let Some(wake) = WAKE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        wake();
    }
}

/// Call after the event loop exists and before it runs. Returns false if the window
/// library's delegate isn't what's expected, in which case Finder opens do nothing.
pub fn install() -> bool {
    // SAFETY: called on the main thread; the method matches the encoding given: no
    // return value, then the object, the selector and two objects.
    unsafe {
        let class = objc_getClass(c"WinitApplicationDelegate".as_ptr());
        if class.is_null() {
            return false;
        }
        let selector = sel_registerName(c"application:openURLs:".as_ptr());
        if class_addMethod(class, selector, open_urls as *const c_void, c"v@:@@".as_ptr()) == 0 {
            return false;
        }
        // Set the delegate again so AppKit notices what it can now do.
        let app = get(objc_getClass(c"NSApplication".as_ptr()), c"sharedApplication");
        let delegate = get(app, c"delegate");
        if !delegate.is_null() {
            set(app, c"setDelegate:", std::ptr::null_mut());
            set(app, c"setDelegate:", delegate);
        }
        true
    }
}

/// `wake` is called when something arrives.
pub fn on_open(wake: impl Fn() + Send + 'static) {
    *WAKE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(wake));
}

/// What has been opened since the last call.
pub fn take() -> Vec<String> {
    std::mem::take(&mut *OPENED.lock().unwrap_or_else(|e| e.into_inner()))
}
