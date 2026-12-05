//! A small safe layer over libmpv: one player handle, its events, and OpenGL rendering.

mod ffi;
mod render;

pub use render::{GetProcAddress, RenderContext};

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fmt;
use std::ptr::{self, NonNull};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum Error {
    /// libmpv couldn't be found or opened.
    Load(String),
    /// libmpv refused a request.
    Mpv(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Load(why) => write!(f, "libmpv couldn't be loaded: {why}"),
            Error::Mpv(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for Error {}

/// How an observed property is delivered.
#[derive(Debug, Clone, Copy)]
pub enum Format {
    Flag,
    Int,
    Double,
    /// Text. List and map properties arrive as JSON.
    Text,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// The property has no value right now.
    None,
    Flag(bool),
    Int(i64),
    Double(f64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Property {
        name: String,
        value: Value,
    },
    StartFile,
    FileLoaded,
    /// `finished` is true only when playback reached the end of the file.
    EndFile {
        finished: bool,
        error: Option<String>,
    },
    Shutdown,
}

type Wake = Box<dyn Fn() + Send + Sync>;

/// Switches for mpv's scripts, which a library built without scripting doesn't have.
/// There is then nothing to switch off.
const SCRIPTING: &[&str] = &["load-scripts", "osc", "ytdl"];

/// One mpv player. The client API may be called from any thread.
pub struct Mpv {
    api: Arc<ffi::Api>,
    handle: NonNull<ffi::Handle>,
    // Boxed twice so the pointer handed to mpv stays put.
    wake: std::sync::Mutex<Option<Box<Wake>>>,
}

// SAFETY: libmpv's client API is documented as thread safe.
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

unsafe extern "C" fn wakeup(data: *mut c_void) {
    // SAFETY: `data` is the boxed `Wake` owned by the `Mpv` that registered it.
    let wake = unsafe { &*(data as *const Wake) };
    wake();
}

fn c_string(s: &str) -> Result<CString, Error> {
    CString::new(s).map_err(|_| Error::Mpv(format!("text contains a zero byte: {s:?}")))
}

impl Mpv {
    /// Loads libmpv and starts a player with `options` set before it initializes.
    pub fn new(options: &[(&str, &str)]) -> Result<Arc<Mpv>, Error> {
        let api = Arc::new(ffi::Api::load()?);
        // SAFETY: plain constructor; a null result is checked.
        let handle = NonNull::new(unsafe { (api.create)() })
            .ok_or_else(|| Error::Mpv("mpv_create failed (the number locale must be \"C\")".into()))?;
        let mpv = Mpv {
            api,
            handle,
            wake: Default::default(),
        };
        for (name, value) in options {
            let (n, v) = (c_string(name)?, c_string(value)?);
            // SAFETY: valid handle and NUL-terminated strings.
            let code = unsafe { (mpv.api.set_option_string)(mpv.raw(), n.as_ptr(), v.as_ptr()) };
            if code == ffi::ERROR_OPTION_NOT_FOUND && SCRIPTING.contains(name) {
                continue;
            }
            mpv.check(code, &format!("option {name}={value}"))?;
        }
        // SAFETY: valid, not yet initialized handle.
        let code = unsafe { (mpv.api.initialize)(mpv.raw()) };
        mpv.check(code, "initialize")?;
        Ok(Arc::new(mpv))
    }

    pub(crate) fn raw(&self) -> *mut ffi::Handle {
        self.handle.as_ptr()
    }

    pub(crate) fn api(&self) -> &Arc<ffi::Api> {
        &self.api
    }

    pub(crate) fn check(&self, code: c_int, what: &str) -> Result<(), Error> {
        if code >= 0 {
            Ok(())
        } else {
            Err(Error::Mpv(format!("{what}: {}", self.api.message(code))))
        }
    }

    /// Runs an input command. Each argument is passed as is, so file names need no quoting.
    pub fn command(&self, args: &[&str]) -> Result<(), Error> {
        let owned = args.iter().map(|a| c_string(a)).collect::<Result<Vec<_>, _>>()?;
        let mut pointers: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).collect();
        pointers.push(ptr::null());
        // SAFETY: a NULL-terminated array of strings that outlive the call.
        let code = unsafe { (self.api.command)(self.raw(), pointers.as_ptr()) };
        self.check(code, args.first().copied().unwrap_or("command"))
    }

    pub fn set(&self, name: &str, value: &str) -> Result<(), Error> {
        let (n, v) = (c_string(name)?, c_string(value)?);
        // SAFETY: valid handle and NUL-terminated strings.
        let code = unsafe { (self.api.set_property_string)(self.raw(), n.as_ptr(), v.as_ptr()) };
        self.check(code, name)
    }

    pub fn get(&self, name: &str) -> Option<String> {
        let n = c_string(name).ok()?;
        // SAFETY: the returned string is copied and then freed with mpv_free.
        unsafe {
            let text = (self.api.get_property_string)(self.raw(), n.as_ptr());
            if text.is_null() {
                return None;
            }
            let out = CStr::from_ptr(text).to_string_lossy().into_owned();
            (self.api.free)(text.cast());
            Some(out)
        }
    }

    pub fn observe(&self, name: &str, format: Format) -> Result<(), Error> {
        let n = c_string(name)?;
        let format = match format {
            Format::Flag => ffi::FORMAT_FLAG,
            Format::Int => ffi::FORMAT_INT64,
            Format::Double => ffi::FORMAT_DOUBLE,
            Format::Text => ffi::FORMAT_STRING,
        };
        // SAFETY: valid handle and NUL-terminated string.
        let code = unsafe { (self.api.observe_property)(self.raw(), 0, n.as_ptr(), format) };
        self.check(code, name)
    }

    /// `wake` is called from mpv's threads whenever there are events to read.
    /// It must not call back into mpv.
    pub fn on_wakeup(&self, wake: impl Fn() + Send + Sync + 'static) {
        let boxed: Box<Wake> = Box::new(Box::new(wake));
        let data = &*boxed as *const Wake as *mut c_void;
        let mut slot = self.wake.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: `boxed` is kept in `self.wake` for as long as mpv may call it.
        unsafe { (self.api.set_wakeup_callback)(self.raw(), Some(wakeup), data) };
        *slot = Some(boxed);
    }

    /// The next waiting event, waiting up to `timeout` seconds. Events Fireside has no
    /// use for are skipped. Call from one thread only.
    pub fn wait_event(&self, timeout: f64) -> Option<Event> {
        loop {
            // SAFETY: the event and its data stay valid until the next call, and are
            // copied out before returning.
            unsafe {
                let event = &*(self.api.wait_event)(self.raw(), timeout);
                return Some(match event.event_id {
                    ffi::EVENT_NONE => return None,
                    ffi::EVENT_SHUTDOWN => Event::Shutdown,
                    ffi::EVENT_START_FILE => Event::StartFile,
                    ffi::EVENT_FILE_LOADED => Event::FileLoaded,
                    ffi::EVENT_END_FILE => {
                        let end = &*(event.data as *const ffi::EventEndFile);
                        Event::EndFile {
                            finished: end.reason == ffi::END_FILE_EOF,
                            error: (end.reason == ffi::END_FILE_ERROR).then(|| self.api.message(end.error)),
                        }
                    }
                    ffi::EVENT_PROPERTY_CHANGE => {
                        let property = &*(event.data as *const ffi::EventProperty);
                        let name = CStr::from_ptr(property.name).to_string_lossy().into_owned();
                        let value = match property.format {
                            ffi::FORMAT_FLAG => Value::Flag(*(property.data as *const c_int) != 0),
                            ffi::FORMAT_INT64 => Value::Int(*(property.data as *const i64)),
                            ffi::FORMAT_DOUBLE => Value::Double(*(property.data as *const f64)),
                            ffi::FORMAT_STRING => {
                                let text = *(property.data as *const *const c_char);
                                Value::Text(CStr::from_ptr(text).to_string_lossy().into_owned())
                            }
                            _ => Value::None,
                        };
                        Event::Property { name, value }
                    }
                    _ => continue,
                });
            }
        }
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        // SAFETY: render contexts hold an `Arc<Mpv>`, so none can outlive this.
        unsafe {
            (self.api.set_wakeup_callback)(self.raw(), None, ptr::null_mut());
            (self.api.terminate_destroy)(self.raw());
        }
    }
}
