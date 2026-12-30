// SPDX-License-Identifier: GPL-3.0-or-later
// Unsafe code is required here solely for dynamic OpenGL/EGL/GLX symbol lookup
// (`eglGetProcAddress` / `glXGetProcAddressARB` / `dlopen` / `dlsym`) and querying
// `glGetIntegerv(GL_FRAMEBUFFER_BINDING)` for `GtkGLArea` rendering (docs/05-player.md).
#![allow(unsafe_code)]

//! GTK3 `GtkOverlay` + `GtkGLArea` + transparent WebKitGTK video surface for the in-window
//! `libmpv` back end. Works on both KDE/Qt and GTK desktops (Wayland & X11).

use std::cell::{Cell, RefCell};
use std::ffi::{CString, c_char, c_void};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use gtk::prelude::*;
use moonreel_player::VideoRect;
use moonreel_player::embedded::{EmbeddedRenderer, RenderBinder, VideoSurface, reset_lc_numeric};
use webkit2gtk::WebViewExt;

const GL_FRAMEBUFFER_BINDING: u32 = 0x8CA6;
const MINI_WIDTH: i32 = 320;
const MINI_HEIGHT: i32 = 180;
const MINI_MARGIN: i32 = 16;

type GlGetIntegervFn = unsafe extern "C" fn(u32, *mut i32);
type GetProcAddressFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;

struct GlLibs {
    handles: Vec<*mut c_void>,
    egl_get_proc: Option<GetProcAddressFn>,
    glx_get_proc: Option<GetProcAddressFn>,
}

// SAFETY: `dlopen` handles and function pointers are process-global immutable pointers valid for
// the lifetime of the app.
unsafe impl Send for GlLibs {}
unsafe impl Sync for GlLibs {}

static GL_LIBS: OnceLock<GlLibs> = OnceLock::new();

fn gl_libs() -> &'static GlLibs {
    GL_LIBS.get_or_init(|| {
        let names = [
            c"libEGL.so.1",
            c"libGLESv2.so.2",
            c"libGL.so.1",
            c"libOpenGL.so.0",
        ];
        let mut handles = Vec::new();
        for name in names {
            // SAFETY: `name` is a static NUL-terminated library filename.
            let handle = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL) };
            if !handle.is_null() {
                handles.push(handle);
            }
        }
        let find = |sym_name: &std::ffi::CStr| -> Option<GetProcAddressFn> {
            for &handle in &handles {
                // SAFETY: `handle` came from `dlopen` and `sym_name` is NUL-terminated.
                let sym = unsafe { libc::dlsym(handle, sym_name.as_ptr()) };
                if !sym.is_null() {
                    // SAFETY: `eglGetProcAddress` / `glXGetProcAddressARB` share C ABI
                    // `void* (*)(const char*)`.
                    return Some(unsafe {
                        std::mem::transmute::<*mut c_void, GetProcAddressFn>(sym)
                    });
                }
            }
            None
        };
        GlLibs {
            egl_get_proc: find(c"eglGetProcAddress"),
            glx_get_proc: find(c"glXGetProcAddressARB").or_else(|| find(c"glXGetProcAddress")),
            handles,
        }
    })
}

fn prefer_glx() -> bool {
    if let Ok(backend) = std::env::var("GDK_BACKEND") {
        let lower = backend.to_ascii_lowercase();
        if lower == "x11" {
            return true;
        }
        if lower == "wayland" {
            return false;
        }
    }
    std::env::var_os("WAYLAND_DISPLAY").is_none()
}

fn lookup_gl_proc(name: &str) -> *mut c_void {
    let Ok(c_name) = CString::new(name) else {
        return std::ptr::null_mut();
    };
    let libs = gl_libs();
    // On Wayland (EGL) prefer eglGetProcAddress; on X11 (GLX) prefer glXGetProcAddressARB
    // so libglvnd's EGL stub does not shadow the active GLX context.
    let order = if prefer_glx() {
        [libs.glx_get_proc, libs.egl_get_proc]
    } else {
        [libs.egl_get_proc, libs.glx_get_proc]
    };
    for getter in order.into_iter().flatten() {
        // SAFETY: `c_name` is NUL-terminated and valid for the duration of the call.
        let ptr = unsafe { getter(c_name.as_ptr()) };
        if !ptr.is_null() {
            return ptr;
        }
    }
    for &handle in &libs.handles {
        // SAFETY: `handle` came from `dlopen` and `c_name` is NUL-terminated.
        let sym = unsafe { libc::dlsym(handle, c_name.as_ptr()) };
        if !sym.is_null() {
            return sym;
        }
    }
    // SAFETY: `RTLD_DEFAULT` searches already-loaded global symbols.
    unsafe { libc::dlsym(libc::RTLD_DEFAULT, c_name.as_ptr()) }
}

fn current_framebuffer() -> i32 {
    let sym = lookup_gl_proc("glGetIntegerv");
    if sym.is_null() {
        return 0;
    }
    // SAFETY: `glGetIntegerv` has standard C ABI `void (*)(GLenum, GLint*)`.
    let get_int: GlGetIntegervFn = unsafe { std::mem::transmute(sym) };
    let mut fbo = 0i32;
    unsafe {
        get_int(GL_FRAMEBUFFER_BINDING, &mut fbo);
    }
    fbo
}

fn opaque_canvas_rgba(light: bool) -> gdk::RGBA {
    if light {
        gdk::RGBA::new(
            0xF5 as f64 / 255.0,
            0xF6 as f64 / 255.0,
            0xF9 as f64 / 255.0,
            1.0,
        )
    } else {
        gdk::RGBA::new(
            0x0C as f64 / 255.0,
            0x10 as f64 / 255.0,
            0x18 as f64 / 255.0,
            1.0,
        )
    }
}

fn reset_gl_area_geometry(area: &gtk::GLArea) {
    area.set_halign(gtk::Align::Fill);
    area.set_valign(gtk::Align::Fill);
    area.set_margin_start(0);
    area.set_margin_top(0);
    area.set_margin_end(0);
    area.set_margin_bottom(0);
    area.set_size_request(-1, -1);
}

/// GTK-thread-only handles for the mounted overlay.
struct Mounted {
    overlay: gtk::Overlay,
    gl_area: gtk::GLArea,
    webview: webkit2gtk::WebView,
    renderer: RefCell<Option<EmbeddedRenderer>>,
    redraw_queued: Arc<AtomicBool>,
    mini_active: Cell<bool>,
}

thread_local! {
    static MOUNTED: RefCell<Option<Rc<Mounted>>> = const { RefCell::new(None) };
}

fn with_mounted<F: FnOnce(&Rc<Mounted>)>(f: F) {
    MOUNTED.with(|slot| {
        if let Some(mounted) = slot.borrow().as_ref() {
            f(mounted);
        }
    });
}

fn bind_renderer(mounted: &Rc<Mounted>, binder: &RenderBinder) {
    // Realizing the area and attaching both come here, and libmpv allows one render context.
    if mounted.renderer.borrow().is_some() {
        return;
    }
    mounted.gl_area.make_current();
    if let Some(err) = mounted.gl_area.error() {
        tracing::warn!(%err, "GtkGLArea has an OpenGL context error; skipping libmpv bind");
        binder.report(Err(err.to_string()));
        return;
    }
    match binder.bind_opengl(lookup_gl_proc) {
        Ok(mut renderer) => {
            let queued = mounted.redraw_queued.clone();
            renderer.set_update_callback(move || {
                // Throttle redraws to at most one pending idle callback on the GTK main loop.
                if !queued.swap(true, Ordering::AcqRel) {
                    let queued_inner = queued.clone();
                    glib::idle_add_once(move || {
                        queued_inner.store(false, Ordering::Release);
                        with_mounted(|m| {
                            // Only redraw the GtkGLArea; calling overlay.queue_draw() here would
                            // force WebKitGTK to repaint the entire fullscreen WebView at 60 FPS.
                            m.gl_area.queue_render();
                        });
                    });
                }
            });
            *mounted.renderer.borrow_mut() = Some(renderer);
            mounted.gl_area.queue_render();
            mounted.overlay.queue_draw();
            tracing::info!("attached libmpv OpenGL render context to GtkGLArea");
            binder.report(Ok(()));
        }
        Err(err) => {
            tracing::error!(%err, "failed to bind libmpv OpenGL render context");
            binder.report(Err(err));
        }
    }
}

/// Thread-safe handle shared between `EmbeddedMpv` and the Tauri window setup.
#[derive(Default)]
pub struct GtkVideoSurface {
    pending_binder: Arc<Mutex<Option<Arc<RenderBinder>>>>,
    installed: Arc<AtomicBool>,
    light_theme: Arc<AtomicBool>,
}

impl GtkVideoSurface {
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates the opaque canvas fallback colour used when the video surface is hidden.
    pub fn set_light_theme(&self, light: bool) {
        self.light_theme.store(light, Ordering::Release);
        if !self.installed.load(Ordering::Acquire) {
            return;
        }
        glib::idle_add_once(move || {
            with_mounted(|mounted| {
                if !mounted.gl_area.is_visible() {
                    mounted
                        .webview
                        .set_background_color(&opaque_canvas_rgba(light));
                }
            });
        });
    }

    /// Synchronously frees the OpenGL render context on the GTK main thread during `RunEvent::Exit`
    /// before `state.close()` shuts down `libmpv`, avoiding a deadlock on the blocked main loop.
    pub fn detach_sync_on_exit(&self) {
        {
            let mut guard = self
                .pending_binder
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = None;
        }
        if !self.installed.load(Ordering::Acquire) {
            return;
        }
        with_mounted(|mounted| {
            if mounted.gl_area.is_realized() {
                mounted.gl_area.make_current();
            }
            *mounted.renderer.borrow_mut() = None;
            mounted.mini_active.set(false);
            mounted.gl_area.set_visible(false);
        });
    }

    /// Reparents the Tauri window's `WebKitWebView` inside a `GtkOverlay` over a `GtkGLArea`.
    pub fn install(&self, window: &tauri::WebviewWindow) -> tauri::Result<()> {
        let pending = self.pending_binder.clone();
        let installed = self.installed.clone();
        window.with_webview(move |webview| {
            reset_lc_numeric();
            let view = webview.inner();
            let Some(parent) = view.parent() else {
                tracing::warn!("webview has no GTK parent container; embedded surface skipped");
                return;
            };
            let Ok(container) = parent.downcast::<gtk::Container>() else {
                tracing::warn!("webview parent is not a GtkContainer; embedded surface skipped");
                return;
            };

            let gl_area = gtk::GLArea::new();
            gl_area.set_has_alpha(false);
            gl_area.set_auto_render(false);
            gl_area.set_hexpand(true);
            gl_area.set_vexpand(true);
            gl_area.set_visible(false);

            let overlay = gtk::Overlay::new();
            overlay.set_hexpand(true);
            overlay.set_vexpand(true);

            container.remove(&view);
            overlay.add(&gl_area);
            overlay.add_overlay(&view);
            overlay.set_overlay_pass_through(&view, false);

            // Tauri 2 (wry) uses a gtk::Box as the window's root container; pack with expand+fill
            // so the overlay fills the entire window rather than collapsing.
            if let Some(vbox) = container.downcast_ref::<gtk::Box>() {
                vbox.pack_start(&overlay, true, true, 0);
            } else {
                container.add(&overlay);
            }
            overlay.show();
            view.show();

            let mounted = Rc::new(Mounted {
                overlay: overlay.clone(),
                gl_area: gl_area.clone(),
                webview: view.clone(),
                renderer: RefCell::new(None),
                redraw_queued: Arc::new(AtomicBool::new(false)),
                mini_active: Cell::new(false),
            });

            let realize_mounted = mounted.clone();
            let realize_pending = pending.clone();
            gl_area.connect_realize(move |_| {
                reset_lc_numeric();
                let binder = realize_pending.lock().ok().and_then(|guard| guard.clone());
                if let Some(binder) = binder {
                    bind_renderer(&realize_mounted, &binder);
                }
            });

            let render_mounted = mounted.clone();
            gl_area.connect_render(move |area, _ctx| {
                let scale = area.scale_factor().max(1);
                let width = area.allocated_width().max(1) * scale;
                let height = area.allocated_height().max(1) * scale;
                let fbo = current_framebuffer();
                if let Some(renderer) = render_mounted.renderer.borrow().as_ref()
                    && let Err(err) = renderer.render(fbo, width, height)
                {
                    tracing::warn!(%err, "libmpv frame render error");
                }
                glib::Propagation::Stop
            });

            let unrealize_mounted = mounted.clone();
            gl_area.connect_unrealize(move |area| {
                area.make_current();
                *unrealize_mounted.renderer.borrow_mut() = None;
            });

            MOUNTED.with(|slot| {
                *slot.borrow_mut() = Some(mounted);
            });
            installed.store(true, Ordering::Release);
            tracing::info!("GTK3 GtkOverlay + GtkGLArea video surface installed");
        })?;
        Ok(())
    }
}

impl VideoSurface for GtkVideoSurface {
    fn attach(&self, binder: RenderBinder) -> Result<(), String> {
        if !self.installed.load(Ordering::Acquire) {
            return Err("the window has no video surface".to_string());
        }
        {
            let mut guard = self
                .pending_binder
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = Some(Arc::new(binder));
        }
        let pending = self.pending_binder.clone();
        glib::idle_add_once(move || {
            with_mounted(|mounted| {
                if mounted.gl_area.is_realized() {
                    let binder = pending.lock().ok().and_then(|guard| guard.clone());
                    if let Some(binder) = binder {
                        bind_renderer(mounted, &binder);
                    }
                }
            });
        });
        Ok(())
    }

    fn set_visible(&self, visible: bool) {
        if !self.installed.load(Ordering::Acquire) {
            return;
        }
        let pending = self.pending_binder.clone();
        let light = self.light_theme.load(Ordering::Acquire);
        glib::idle_add_once(move || {
            with_mounted(|mounted| {
                mounted.gl_area.set_visible(visible);
                if visible {
                    let was_realized = mounted.gl_area.is_realized();
                    if !was_realized {
                        mounted.gl_area.realize();
                    }
                    if was_realized
                        && mounted.renderer.borrow().is_none()
                        && mounted.gl_area.is_realized()
                    {
                        let binder = pending.lock().ok().and_then(|guard| guard.clone());
                        if let Some(binder) = binder {
                            bind_renderer(mounted, &binder);
                        }
                    }
                } else {
                    mounted.mini_active.set(false);
                    reset_gl_area_geometry(&mounted.gl_area);
                }
                let bg = if visible {
                    gdk::RGBA::new(0.0, 0.0, 0.0, 0.0)
                } else {
                    opaque_canvas_rgba(light)
                };
                mounted.webview.set_background_color(&bg);
                mounted.overlay.queue_draw();
            });
        });
    }

    fn set_mini_player(&self, mini: bool) {
        if !self.installed.load(Ordering::Acquire) {
            return;
        }
        glib::idle_add_once(move || {
            with_mounted(|mounted| {
                mounted.mini_active.set(mini);
                let area = &mounted.gl_area;
                if mini {
                    if mounted.renderer.borrow().is_some() {
                        area.set_visible(true);
                        mounted
                            .webview
                            .set_background_color(&gdk::RGBA::new(0.0, 0.0, 0.0, 0.0));
                    }
                    area.set_halign(gtk::Align::End);
                    area.set_valign(gtk::Align::End);
                    area.set_margin_start(0);
                    area.set_margin_top(0);
                    area.set_margin_end(MINI_MARGIN);
                    area.set_margin_bottom(MINI_MARGIN);
                    area.set_size_request(MINI_WIDTH, MINI_HEIGHT);
                } else {
                    area.set_halign(gtk::Align::Fill);
                    area.set_valign(gtk::Align::Fill);
                    area.set_margin_start(0);
                    area.set_margin_top(0);
                    area.set_margin_end(0);
                    area.set_margin_bottom(0);
                    area.set_size_request(-1, -1);
                }
                area.queue_render();
                mounted.overlay.queue_draw();
            });
        });
    }

    fn set_rect(&self, rect: Option<VideoRect>) {
        if !self.installed.load(Ordering::Acquire) {
            return;
        }
        glib::idle_add_once(move || {
            with_mounted(|mounted| {
                // Ignore stale DOM ResizeObserver/scroll rect updates while mini-player is active.
                if mounted.mini_active.get() {
                    return;
                }
                let area = &mounted.gl_area;
                if let Some(rect) = rect {
                    area.set_halign(gtk::Align::Start);
                    area.set_valign(gtk::Align::Start);
                    area.set_margin_start(rect.x.max(0));
                    area.set_margin_top(rect.y.max(0));
                    area.set_margin_end(0);
                    area.set_margin_bottom(0);
                    area.set_size_request(rect.width.max(1), rect.height.max(1));
                } else {
                    area.set_halign(gtk::Align::Fill);
                    area.set_valign(gtk::Align::Fill);
                    area.set_margin_start(0);
                    area.set_margin_top(0);
                    area.set_margin_end(0);
                    area.set_margin_bottom(0);
                    area.set_size_request(-1, -1);
                }
                mounted.gl_area.queue_render();
                mounted.overlay.queue_draw();
            });
        });
    }

    fn detach(&self) {
        {
            let mut guard = self
                .pending_binder
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = None;
        }
        if !self.installed.load(Ordering::Acquire) {
            return;
        }
        let light = self.light_theme.load(Ordering::Acquire);
        glib::idle_add_once(move || {
            with_mounted(|mounted| {
                if mounted.gl_area.is_realized() {
                    mounted.gl_area.make_current();
                }
                *mounted.renderer.borrow_mut() = None;
                mounted.mini_active.set(false);
                reset_gl_area_geometry(&mounted.gl_area);
                mounted.gl_area.set_visible(false);
                mounted
                    .webview
                    .set_background_color(&opaque_canvas_rgba(light));
                mounted.overlay.queue_draw();
            });
        });
    }
}
