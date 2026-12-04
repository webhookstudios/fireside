//! Drawing video into an OpenGL framebuffer with mpv's render API.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::{self, NonNull};
use std::sync::Arc;

use crate::{Error, Mpv, ffi};

/// Looks up an OpenGL function in the current context.
pub type GetProcAddress = Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>;

type Update = Box<dyn Fn() + Send + Sync>;

unsafe extern "C" fn proc_address(data: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `data` is the `GetProcAddress` owned by the render context.
    unsafe {
        let lookup = &*(data as *const GetProcAddress);
        lookup(CStr::from_ptr(name)) as *mut c_void
    }
}

unsafe extern "C" fn updated(data: *mut c_void) {
    // SAFETY: `data` is the boxed `Update` owned by the render context.
    let update = unsafe { &*(data as *const Update) };
    update();
}

/// mpv's renderer. It must be created, used and dropped on the thread that owns the
/// OpenGL context, with that context current.
pub struct RenderContext {
    mpv: Arc<Mpv>,
    handle: NonNull<ffi::RenderHandle>,
    _lookup: Box<GetProcAddress>,
    _update: Box<Update>,
}

// SAFETY: the app only touches this from its render thread; the bounds are needed
// because paint callbacks must be `Send + Sync`.
unsafe impl Send for RenderContext {}
unsafe impl Sync for RenderContext {}

impl RenderContext {
    /// `on_update` is called from mpv's threads when there is something new to draw.
    ///
    /// # Safety
    /// An OpenGL context must be current, and `lookup` must resolve its functions.
    pub unsafe fn new(
        mpv: Arc<Mpv>,
        lookup: GetProcAddress,
        on_update: impl Fn() + Send + Sync + 'static,
    ) -> Result<RenderContext, Error> {
        let lookup = Box::new(lookup);
        let mut init = ffi::OpenGlInitParams {
            get_proc_address: proc_address,
            get_proc_address_ctx: &*lookup as *const GetProcAddress as *mut c_void,
        };
        let api_type = c"opengl";
        let mut params = [
            ffi::RenderParam {
                kind: ffi::RENDER_PARAM_API_TYPE,
                data: api_type.as_ptr() as *mut c_void,
            },
            ffi::RenderParam {
                kind: ffi::RENDER_PARAM_OPENGL_INIT_PARAMS,
                data: (&raw mut init).cast(),
            },
            ffi::RenderParam {
                kind: ffi::RENDER_PARAM_INVALID,
                data: ptr::null_mut(),
            },
        ];
        let mut handle = ptr::null_mut();
        // SAFETY: a terminated parameter list whose pointers live across the call.
        let code = unsafe { (mpv.api().render_context_create)(&mut handle, mpv.raw(), params.as_mut_ptr()) };
        mpv.check(code, "render context")?;
        let handle = NonNull::new(handle).ok_or_else(|| Error::Mpv("no render context".into()))?;
        let update: Box<Update> = Box::new(Box::new(on_update));
        // SAFETY: `update` lives as long as the context.
        unsafe {
            (mpv.api().render_context_set_update_callback)(
                handle.as_ptr(),
                Some(updated),
                &*update as *const Update as *mut c_void,
            );
        }
        Ok(RenderContext {
            mpv,
            handle,
            _lookup: lookup,
            _update: update,
        })
    }

    /// Draws the current frame (letterboxed to fit) into framebuffer `fbo` of the given
    /// size. Doesn't wait for the frame's display time, so the interface never stalls.
    pub fn render(&mut self, fbo: i32, width: i32, height: i32, flip_y: bool) -> Result<(), Error> {
        let mut target = ffi::OpenGlFbo {
            fbo,
            w: width,
            h: height,
            internal_format: 0,
        };
        let mut flip: c_int = flip_y.into();
        let mut block: c_int = 0;
        let mut params = [
            ffi::RenderParam {
                kind: ffi::RENDER_PARAM_OPENGL_FBO,
                data: (&raw mut target).cast(),
            },
            ffi::RenderParam {
                kind: ffi::RENDER_PARAM_FLIP_Y,
                data: (&raw mut flip).cast(),
            },
            ffi::RenderParam {
                kind: ffi::RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
                data: (&raw mut block).cast(),
            },
            ffi::RenderParam {
                kind: ffi::RENDER_PARAM_INVALID,
                data: ptr::null_mut(),
            },
        ];
        let api = self.mpv.api();
        // SAFETY: valid context and a terminated parameter list.
        let code = unsafe {
            (api.render_context_update)(self.handle.as_ptr());
            (api.render_context_render)(self.handle.as_ptr(), params.as_mut_ptr())
        };
        self.mpv.check(code, "render")
    }

    /// Tells mpv a frame reached the screen, which helps its timing.
    pub fn report_swap(&mut self) {
        // SAFETY: valid context.
        unsafe { (self.mpv.api().render_context_report_swap)(self.handle.as_ptr()) }
    }
}

impl Drop for RenderContext {
    fn drop(&mut self) {
        // SAFETY: freed once, before the `Mpv` it belongs to.
        unsafe { (self.mpv.api().render_context_free)(self.handle.as_ptr()) }
    }
}
