//! The parts of libmpv's C API that Fireside uses, loaded when the program starts.
//!
//! Nothing here is linked at build time, so the same source builds on Linux, macOS and
//! Windows without libmpv's headers, and a missing library is an ordinary error.
//! Layouts follow mpv's `client.h`, `render.h` and `render_gl.h` (client API 2.x).

use std::ffi::{CStr, c_char, c_double, c_int, c_ulong, c_void};
use std::path::{Path, PathBuf};

use crate::Error;

pub const ERROR_OPTION_NOT_FOUND: c_int = -5;

pub const FORMAT_STRING: c_int = 1;
pub const FORMAT_FLAG: c_int = 3;
pub const FORMAT_INT64: c_int = 4;
pub const FORMAT_DOUBLE: c_int = 5;

pub const EVENT_NONE: c_int = 0;
pub const EVENT_SHUTDOWN: c_int = 1;
pub const EVENT_START_FILE: c_int = 6;
pub const EVENT_END_FILE: c_int = 7;
pub const EVENT_FILE_LOADED: c_int = 8;
pub const EVENT_PROPERTY_CHANGE: c_int = 22;

pub const END_FILE_EOF: c_int = 0;
pub const END_FILE_ERROR: c_int = 4;

#[repr(C)]
pub struct Event {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct EventProperty {
    pub name: *const c_char,
    pub format: c_int,
    pub data: *mut c_void,
}

/// Only the leading fields of `mpv_event_end_file`.
#[repr(C)]
pub struct EventEndFile {
    pub reason: c_int,
    pub error: c_int,
}

pub const RENDER_PARAM_INVALID: c_int = 0;
pub const RENDER_PARAM_API_TYPE: c_int = 1;
pub const RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
pub const RENDER_PARAM_OPENGL_FBO: c_int = 3;
pub const RENDER_PARAM_FLIP_Y: c_int = 4;
pub const RENDER_PARAM_BLOCK_FOR_TARGET_TIME: c_int = 12;

#[repr(C)]
pub struct RenderParam {
    pub kind: c_int,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct OpenGlInitParams {
    pub get_proc_address: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    pub get_proc_address_ctx: *mut c_void,
}

#[repr(C)]
pub struct OpenGlFbo {
    pub fbo: c_int,
    pub w: c_int,
    pub h: c_int,
    pub internal_format: c_int,
}

pub type Handle = c_void;
pub type RenderHandle = c_void;
pub type Callback = unsafe extern "C" fn(*mut c_void);

macro_rules! api {
    ($($field:ident : $symbol:literal => fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        /// Function pointers into the loaded library.
        pub struct Api {
            $(pub $field: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
            // Keeps the pointers above valid.
            _library: libloading::Library,
        }

        impl Api {
            unsafe fn from_library(library: libloading::Library) -> Result<Api, Error> {
                unsafe {
                    $(let $field = *library
                        .get::<unsafe extern "C" fn($($arg),*) $(-> $ret)?>($symbol)
                        .map_err(|e| Error::Load(e.to_string()))?;)*
                    Ok(Api { $($field,)* _library: library })
                }
            }
        }
    };
}

api! {
    client_api_version: b"mpv_client_api_version\0" => fn() -> c_ulong;
    create: b"mpv_create\0" => fn() -> *mut Handle;
    initialize: b"mpv_initialize\0" => fn(*mut Handle) -> c_int;
    terminate_destroy: b"mpv_terminate_destroy\0" => fn(*mut Handle);
    set_option_string: b"mpv_set_option_string\0" => fn(*mut Handle, *const c_char, *const c_char) -> c_int;
    command: b"mpv_command\0" => fn(*mut Handle, *const *const c_char) -> c_int;
    set_property_string: b"mpv_set_property_string\0" => fn(*mut Handle, *const c_char, *const c_char) -> c_int;
    get_property_string: b"mpv_get_property_string\0" => fn(*mut Handle, *const c_char) -> *mut c_char;
    free: b"mpv_free\0" => fn(*mut c_void);
    observe_property: b"mpv_observe_property\0" => fn(*mut Handle, u64, *const c_char, c_int) -> c_int;
    wait_event: b"mpv_wait_event\0" => fn(*mut Handle, c_double) -> *mut Event;
    set_wakeup_callback: b"mpv_set_wakeup_callback\0" => fn(*mut Handle, Option<Callback>, *mut c_void);
    error_string: b"mpv_error_string\0" => fn(c_int) -> *const c_char;
    render_context_create: b"mpv_render_context_create\0" => fn(*mut *mut RenderHandle, *mut Handle, *mut RenderParam) -> c_int;
    render_context_set_update_callback: b"mpv_render_context_set_update_callback\0" => fn(*mut RenderHandle, Option<Callback>, *mut c_void);
    render_context_update: b"mpv_render_context_update\0" => fn(*mut RenderHandle) -> u64;
    render_context_render: b"mpv_render_context_render\0" => fn(*mut RenderHandle, *mut RenderParam) -> c_int;
    render_context_report_swap: b"mpv_render_context_report_swap\0" => fn(*mut RenderHandle);
    render_context_free: b"mpv_render_context_free\0" => fn(*mut RenderHandle);
}

/// Where libmpv is looked for, best guess first. `FIRESIDE_LIBMPV` names one file and
/// skips the search.
fn candidates() -> Vec<PathBuf> {
    if let Some(path) = std::env::var_os("FIRESIDE_LIBMPV") {
        return vec![PathBuf::from(path)];
    }
    let names: &[&str] = if cfg!(target_os = "windows") {
        &["libmpv-2.dll", "mpv-2.dll"]
    } else if cfg!(target_os = "macos") {
        &["libmpv.2.dylib", "libmpv.dylib"]
    } else {
        &["libmpv.so.2"]
    };
    let mut out = Vec::new();
    // A copy shipped with the app wins over one installed on the system.
    if let Some(dir) = std::env::current_exe().ok().as_deref().and_then(Path::parent) {
        for sub in ["", "lib", "../Frameworks", "../lib/fireside"] {
            out.extend(names.iter().map(|n| dir.join(sub).join(n)));
        }
        out.retain(|p| p.exists());
    }
    out.extend(names.iter().map(PathBuf::from));
    if cfg!(target_os = "macos") {
        for dir in ["/opt/homebrew/lib", "/usr/local/lib"] {
            out.extend(names.iter().map(|n| Path::new(dir).join(n)));
        }
    }
    out
}

impl Api {
    pub fn load() -> Result<Api, Error> {
        let mut last = String::from("no candidates");
        for path in candidates() {
            // SAFETY: loading libmpv runs only its own initializers.
            match unsafe { libloading::Library::new(&path) } {
                Ok(library) => {
                    // SAFETY: the symbol types above match mpv's headers.
                    let api = unsafe { Api::from_library(library)? };
                    let version = unsafe { (api.client_api_version)() };
                    // `c_ulong` is 32 bits on Windows and 64 elsewhere.
                    #[allow(clippy::useless_conversion)]
                    let major = u64::from(version) >> 16;
                    if major != 2 {
                        return Err(Error::Load(format!(
                            "libmpv API {major} is not supported (need 2)"
                        )));
                    }
                    return Ok(api);
                }
                Err(e) => last = e.to_string(),
            }
        }
        Err(Error::Load(last))
    }

    pub fn message(&self, code: c_int) -> String {
        // SAFETY: mpv returns a static string for every code.
        unsafe { CStr::from_ptr((self.error_string)(code)) }
            .to_string_lossy()
            .into_owned()
    }
}
