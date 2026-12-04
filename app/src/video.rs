//! Puts mpv's picture inside the interface. mpv draws into a framebuffer of our own,
//! which is then copied to the video area, so controls can be painted over it.

use std::sync::{Arc, Mutex};

use eframe::egui::{self, PaintCallbackInfo};
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use fireside_core::mpv::{Error, GetProcAddress, Mpv, RenderContext};

struct Target {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    size: (i32, i32),
}

struct Inner {
    render: RenderContext,
    target: Option<Target>,
}

#[derive(Clone)]
pub struct Video(Arc<Mutex<Option<Inner>>>);

impl Video {
    /// Call while the OpenGL context is current (eframe's app creator does).
    pub fn new(mpv: Arc<Mpv>, lookup: GetProcAddress, ctx: egui::Context) -> Result<Video, Error> {
        // SAFETY: eframe runs the app creator with its GL context current.
        let render = unsafe { RenderContext::new(mpv, lookup, move || ctx.request_repaint())? };
        Ok(Video(Arc::new(Mutex::new(Some(Inner { render, target: None })))))
    }

    /// Shows the picture, letterboxed, in `rect`.
    pub fn show(&self, ui: &egui::Ui, rect: egui::Rect) {
        let video = self.clone();
        ui.painter().add(egui::PaintCallback {
            rect,
            callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
                video.paint(&info, painter);
            })),
        });
    }

    fn paint(&self, info: &PaintCallbackInfo, painter: &egui_glow::Painter) {
        let mut slot = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some(inner) = slot.as_mut() else { return };
        let area = info.viewport_in_pixels();
        let clip = info.clip_rect_in_pixels();
        let size = (area.width_px, area.height_px);
        if size.0 <= 0 || size.1 <= 0 {
            return;
        }
        let gl = painter.gl();
        // SAFETY: called by egui with its context current; objects belong to it.
        unsafe {
            if inner.target.as_ref().is_none_or(|t| t.size != size) {
                if let Some(old) = inner.target.take() {
                    delete(gl, old);
                }
                inner.target = create(gl, size);
            }
            let Some(target) = &inner.target else { return };
            // Undo the parts of egui's state that would clip or blend mpv's drawing.
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
            gl.use_program(None);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            let id = target.framebuffer.0.get() as i32;
            if inner.render.render(id, size.0, size.1, true).is_err() {
                return;
            }
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(clip.left_px, clip.from_bottom_px, clip.width_px, clip.height_px);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(target.framebuffer));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, painter.intermediate_fbo());
            gl.blit_framebuffer(
                0,
                0,
                size.0,
                size.1,
                area.left_px,
                area.from_bottom_px,
                area.left_px + size.0,
                area.from_bottom_px + size.1,
                glow::COLOR_BUFFER_BIT,
                glow::NEAREST,
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo());
        }
        inner.render.report_swap();
    }

    /// Frees mpv's renderer while the OpenGL context still exists.
    pub fn close(&self, gl: Option<&glow::Context>) {
        let inner = self.0.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let (Some(gl), Some(Inner { render, target })) = (gl, inner) {
            drop(render);
            if let Some(target) = target {
                // SAFETY: eframe calls `on_exit` with its context current.
                unsafe { delete(gl, target) };
            }
        }
    }
}

unsafe fn create(gl: &glow::Context, size: (i32, i32)) -> Option<Target> {
    unsafe {
        let texture = gl.create_texture().ok()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            size.0,
            size.1,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        let framebuffer = gl.create_framebuffer().ok()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        gl.bind_texture(glow::TEXTURE_2D, None);
        let complete = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
        let target = Target {
            framebuffer,
            texture,
            size,
        };
        if complete {
            Some(target)
        } else {
            delete(gl, target);
            None
        }
    }
}

unsafe fn delete(gl: &glow::Context, target: Target) {
    unsafe {
        gl.delete_framebuffer(target.framebuffer);
        gl.delete_texture(target.texture);
    }
}
