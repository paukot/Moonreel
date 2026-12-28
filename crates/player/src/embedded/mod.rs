// SPDX-License-Identifier: GPL-3.0-or-later
// Unsafe code is required here solely to call libc::setlocale(LC_NUMERIC, "C") as required by
// libmpv and to pass libmpv's raw mpv_handle pointer to RenderContext::new (docs/05-player.md).
#![allow(unsafe_code)]

//! In-window `libmpv` playback back end (`embedded`).
//!
//! Keeps `crates/player` free of GTK and Tauri dependencies: the host implements
//! [`VideoSurface`] to attach [`RenderBinder`] to a native OpenGL surface (a `GtkGLArea` inside
//! a `GtkOverlay` on Linux).

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use async_trait::async_trait;
use libmpv2::events::{Event, PropertyData};
use libmpv2::render::{OpenGLInitParams, RenderContext, RenderParam, RenderParamApiType};
use libmpv2::{Format, Mpv, mpv_end_file_reason};
use moonreel_storage::settings::{Backend, HardwareDecoding};
use tokio::sync::mpsc;

use crate::port::{Media, PlayerPort, PortCommand, PortError, PortEvent, PortEvents};
use crate::types::{BackendInfo, Capabilities, Unavailable, VideoRect};

/// Function signature for resolving OpenGL / EGL / GLES symbols by name.
pub type GlProcLookup = fn(&str) -> *mut c_void;

/// Settings read by the embedded player at start-up and load time.
#[derive(Debug, Clone)]
pub struct EmbeddedSettings {
    pub load_mpv_conf: bool,
    pub disabled_reason: Option<String>,
    pub hardware_decoding: HardwareDecoding,
    pub subtitle_color: String,
    pub subtitle_outline: f64,
}

impl Default for EmbeddedSettings {
    fn default() -> Self {
        Self {
            load_mpv_conf: false,
            disabled_reason: None,
            hardware_decoding: HardwareDecoding::Auto,
            subtitle_color: "#FFFFFF".to_string(),
            subtitle_outline: 2.0,
        }
    }
}

/// Host-implemented video surface that displays frames rendered by libmpv.
pub trait VideoSurface: Send + Sync {
    /// Attaches a `libmpv` render binder to the native OpenGL surface.
    fn attach(&self, binder: RenderBinder) -> Result<(), String>;
    /// Shows or hides the video surface and switches the WebView transparency accordingly.
    fn set_visible(&self, visible: bool);
    /// Switches between full-window video and the 320x180 corner mini-player without recreating
    /// the OpenGL context.
    fn set_mini_player(&self, mini: bool);
    /// Positions the video surface inside a bounded DOM rectangle (`Some`) or full-window (`None`).
    fn set_rect(&self, rect: Option<VideoRect>);
    /// Detaches and drops any active [`EmbeddedRenderer`] before the underlying `mpv_handle` is
    /// destroyed.
    fn detach(&self);
}

/// No-op video surface for headless tests and platforms without an attached surface.
#[derive(Debug, Default)]
pub struct NoopSurface;

impl VideoSurface for NoopSurface {
    fn attach(&self, _binder: RenderBinder) -> Result<(), String> {
        Ok(())
    }

    fn set_visible(&self, _visible: bool) {}

    fn set_mini_player(&self, _mini: bool) {}

    fn set_rect(&self, _rect: Option<VideoRect>) {}

    fn detach(&self) {}
}

/// Opaque handle handed to [`VideoSurface::attach`] so the host's OpenGL thread can create an
/// [`EmbeddedRenderer`] once the GL context is current.
pub struct RenderBinder {
    mpv: Arc<Mpv>,
}

impl RenderBinder {
    /// Creates an OpenGL [`EmbeddedRenderer`] bound to the current GL context.
    ///
    /// Must be called on the thread where the OpenGL context is current (e.g. `GtkGLArea::realize`).
    pub fn bind_opengl(&self, lookup: GlProcLookup) -> Result<EmbeddedRenderer, String> {
        let mpv = self.mpv.clone();
        let params = vec![
            RenderParam::ApiType(RenderParamApiType::OpenGl),
            RenderParam::InitParams(OpenGLInitParams {
                get_proc_address: resolve_gl_proc,
                ctx: lookup,
            }),
        ];
        // SAFETY: `EmbeddedRenderer` owns `mpv` in its second field, which is dropped strictly
        // after `ctx` (Rust drops struct fields in declaration order), guaranteeing `mpv` outlives
        // the `RenderContext`.
        let mpv_static: &'static Mpv = unsafe { &*Arc::as_ptr(&mpv) };
        let ctx = mpv_static
            .create_render_context(params)
            .map_err(|err| format!("failed to create libmpv render context: {err}"))?;
        Ok(EmbeddedRenderer { ctx, _mpv: mpv })
    }
}

fn resolve_gl_proc(lookup: &GlProcLookup, name: &str) -> *mut c_void {
    lookup(name)
}

/// OpenGL renderer wrapping `libmpv2::render::RenderContext`.
pub struct EmbeddedRenderer {
    // Field order is load-bearing: `ctx` MUST drop before `_mpv`.
    ctx: RenderContext<'static>,
    _mpv: Arc<Mpv>,
}

impl EmbeddedRenderer {
    /// Registers a callback invoked by libmpv whenever a new video frame is ready.
    ///
    /// The callback must not call any mpv or OpenGL APIs directly; it should only schedule a
    /// redraw on the UI/GL thread.
    pub fn set_update_callback<F: Fn() + Send + 'static>(&mut self, callback: F) {
        self.ctx.set_update_callback(callback);
    }

    /// Renders the current video frame into OpenGL framebuffer `fbo` with the given pixel size.
    pub fn render(&self, fbo: i32, width: i32, height: i32) -> Result<(), String> {
        self.ctx
            .render::<GlProcLookup>(fbo, width, height, true)
            .map_err(|err| format!("libmpv render failed: {err}"))
    }
}

/// Resets `LC_NUMERIC` to `"C"`, which libmpv requires (GTK overrides it during initialization).
pub fn reset_lc_numeric() {
    // SAFETY: `c"C"` is a valid static NUL-terminated locale string.
    unsafe {
        libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
    }
}

/// Probes whether `libmpv` can initialize on this machine and returns its version string.
pub fn probe_libmpv() -> Result<String, String> {
    reset_lc_numeric();
    let mpv = Mpv::with_initializer(|init| {
        init.set_property("vo", "libmpv")?;
        init.set_property("config", "no")?;
        init.set_property("idle", "yes")?;
        init.set_property("osc", "no")?;
        Ok(())
    })
    .map_err(|err| format!("libmpv probe failed: {err}"))?;
    let version = mpv
        .get_property::<String>("mpv-version")
        .unwrap_or_else(|_| "libmpv".to_string());
    Ok(version)
}

struct Running {
    mpv: Arc<Mpv>,
    sender: Arc<Mutex<Option<mpsc::UnboundedSender<PortEvent>>>>,
    stop_events: Arc<AtomicBool>,
    event_thread: Option<JoinHandle<()>>,
}

/// In-window `libmpv` player back end.
pub struct EmbeddedMpv {
    surface: Arc<dyn VideoSurface>,
    settings: Box<dyn Fn() -> EmbeddedSettings + Send + Sync>,
    state: Mutex<Option<Running>>,
    probed: Mutex<Option<Result<String, String>>>,
}

impl EmbeddedMpv {
    pub fn new(
        surface: Arc<dyn VideoSurface>,
        settings: Box<dyn Fn() -> EmbeddedSettings + Send + Sync>,
    ) -> Self {
        Self {
            surface,
            settings,
            state: Mutex::new(None),
            probed: Mutex::new(None),
        }
    }

    fn probe_cached(&self) -> Result<String, String> {
        let mut guard = self
            .probed
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(result) = guard.as_ref() {
            return result.clone();
        }
        let result = probe_libmpv();
        *guard = Some(result.clone());
        result
    }

    fn ensure_started(&self) -> Result<(), PortError> {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.is_some() {
            return Ok(());
        }
        let settings = (self.settings)();
        if let Some(reason) = settings.disabled_reason {
            return Err(PortError(format!("embedded player disabled: {reason}")));
        }

        reset_lc_numeric();
        let hwdec = match settings.hardware_decoding {
            HardwareDecoding::Auto => "auto-safe",
            HardwareDecoding::Off => "no",
        };
        let mpv = Arc::new(
            Mpv::with_initializer(|init| {
                init.set_property("vo", "libmpv")?;
                init.set_property("hwdec", hwdec)?;
                init.set_property("video-sync", "audio")?;
                init.set_property("icc-profile-auto", "no")?;
                init.set_property("target-prim", "bt.709")?;
                init.set_property("target-trc", "srgb")?;
                init.set_property("config", if settings.load_mpv_conf { "yes" } else { "no" })?;
                init.set_property("osc", "no")?;
                init.set_property("input-default-bindings", "no")?;
                init.set_property("input-vo-keyboard", "no")?;
                init.set_property("cursor-autohide", "no")?;
                init.set_property("keep-open", "yes")?;
                init.set_property("idle", "yes")?;
                init.set_property("ytdl", "no")?;
                init.set_property("sub-auto", "no")?;
                init.set_property("sub-color", settings.subtitle_color.as_str())?;
                init.set_property("sub-border-size", settings.subtitle_outline)?;
                init.set_property("audio-client-name", "Moonreel")?;
                Ok(())
            })
            .map_err(|err| PortError(format!("libmpv initialization failed: {err}")))?,
        );

        let binder = RenderBinder { mpv: mpv.clone() };
        if let Err(err) = self.surface.attach(binder) {
            return Err(PortError(format!("video surface attach failed: {err}")));
        }

        let events_client = mpv
            .create_client(Some("moonreel-events"))
            .map_err(|err| PortError(format!("libmpv event client failed: {err}")))?;
        let observe = |name: &str, format: Format, id: u64| {
            let _ = events_client.observe_property(name, format, id);
        };
        observe("time-pos", Format::Double, 1);
        observe("duration", Format::Double, 2);
        observe("pause", Format::Flag, 3);
        observe("paused-for-cache", Format::Flag, 4);
        observe("volume", Format::Double, 5);
        observe("mute", Format::Flag, 6);
        observe("speed", Format::Double, 7);
        observe("sub-visibility", Format::Flag, 8);

        let sender: Arc<Mutex<Option<mpsc::UnboundedSender<PortEvent>>>> =
            Arc::new(Mutex::new(None));
        let stop_events = Arc::new(AtomicBool::new(false));
        let thread_sender = sender.clone();
        let thread_stop = stop_events.clone();

        let event_thread = std::thread::Builder::new()
            .name("moonreel-libmpv-events".to_string())
            .spawn(move || {
                drain_events(events_client, thread_sender, thread_stop);
            })
            .map_err(|err| PortError(format!("failed to spawn libmpv event thread: {err}")))?;

        *guard = Some(Running {
            mpv,
            sender,
            stop_events,
            event_thread: Some(event_thread),
        });
        Ok(())
    }

    fn shutdown(&self) {
        self.surface.set_visible(false);
        self.surface.detach();
        let running = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(mut running) = running {
            running.stop_events.store(true, Ordering::SeqCst);
            if let Ok(mut tx) = running.sender.lock() {
                *tx = None;
            }
            let _ = running.mpv.command("quit", &[]);
            if let Some(handle) = running.event_thread.take() {
                let _ = handle.join();
            }
        }
    }
}

impl Drop for EmbeddedMpv {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn emit(sender: &Arc<Mutex<Option<mpsc::UnboundedSender<PortEvent>>>>, event: PortEvent) {
    if let Ok(guard) = sender.lock()
        && let Some(tx) = guard.as_ref()
    {
        let _ = tx.send(event);
    }
}

fn drain_events(
    client: Mpv,
    sender: Arc<Mutex<Option<mpsc::UnboundedSender<PortEvent>>>>,
    stop: Arc<AtomicBool>,
) {
    while !stop.load(Ordering::Relaxed) {
        let Some(next) = client.wait_event(0.25) else {
            continue;
        };
        match next {
            Ok(Event::Shutdown) => {
                emit(&sender, PortEvent::Closed);
                break;
            }
            Ok(Event::FileLoaded) => emit(&sender, PortEvent::Loaded),
            Ok(Event::Seek) => emit(&sender, PortEvent::Seeking),
            Ok(Event::PlaybackRestart) => {
                if let Ok(pos) = client.get_property::<f64>("time-pos") {
                    emit(&sender, PortEvent::Seeked(pos));
                }
            }
            Ok(Event::EndFile(mpv_end_file_reason::Eof)) => emit(&sender, PortEvent::EndOfFile),
            Ok(Event::EndFile(mpv_end_file_reason::Error)) => {
                emit(
                    &sender,
                    PortEvent::Failed("libmpv playback error".to_string()),
                );
            }
            Ok(Event::PropertyChange { name, change, .. }) => match (name, change) {
                ("time-pos", PropertyData::Double(pos)) => emit(&sender, PortEvent::Position(pos)),
                ("duration", PropertyData::Double(dur)) if dur > 0.0 => {
                    emit(&sender, PortEvent::Duration(dur));
                }
                ("pause", PropertyData::Flag(paused)) => emit(&sender, PortEvent::Paused(paused)),
                ("paused-for-cache", PropertyData::Flag(buf)) => {
                    emit(&sender, PortEvent::Buffering(buf));
                }
                ("volume", PropertyData::Double(vol)) => {
                    emit(&sender, PortEvent::Volume(vol.clamp(0.0, 100.0) as u8));
                }
                ("mute", PropertyData::Flag(muted)) => emit(&sender, PortEvent::Muted(muted)),
                ("speed", PropertyData::Double(speed)) => emit(&sender, PortEvent::Speed(speed)),
                ("sub-visibility", PropertyData::Flag(vis)) => {
                    emit(&sender, PortEvent::SubtitlesVisible(vis));
                }
                _ => {}
            },
            Err(err) => {
                tracing::warn!(%err, "libmpv event error");
                emit(&sender, PortEvent::Failed(format!("libmpv error: {err}")));
            }
            _ => {}
        }
    }
}

#[async_trait]
impl PlayerPort for EmbeddedMpv {
    fn backend(&self) -> Backend {
        Backend::Embedded
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            control: true,
            position: true,
            seek: true,
            volume: true,
            speed: true,
            subtitles: true,
            quality_switch: false,
            overlay_ui: true,
            mini_player: true,
        }
    }

    async fn info(&self) -> BackendInfo {
        let settings = (self.settings)();
        if settings.disabled_reason.is_some() {
            return BackendInfo {
                backend: Backend::Embedded,
                available: false,
                path: None,
                version: None,
                reason: Some(Unavailable::InitFailed),
                control: true,
                used: false,
            };
        }
        match self.probe_cached() {
            Ok(version) => BackendInfo {
                backend: Backend::Embedded,
                available: true,
                path: None,
                version: Some(version),
                reason: None,
                control: true,
                used: false,
            },
            Err(reason) => {
                tracing::warn!(%reason, "embedded libmpv unavailable");
                BackendInfo {
                    backend: Backend::Embedded,
                    available: false,
                    path: None,
                    version: None,
                    reason: Some(Unavailable::InitFailed),
                    control: true,
                    used: false,
                }
            }
        }
    }

    async fn load(&self, media: Media) -> Result<PortEvents, PortError> {
        // Show the native OpenGL surface before loading so GtkGLArea realizes and binds
        // libmpv's RenderContext before the first video frame is decoded.
        self.surface.set_visible(true);
        self.ensure_started()?;
        let (tx, rx) = mpsc::unbounded_channel();
        {
            let guard = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let running = guard
                .as_ref()
                .ok_or_else(|| PortError("embedded player not running".to_string()))?;
            if let Ok(mut slot) = running.sender.lock() {
                *slot = Some(tx);
            }
            let settings = (self.settings)();
            let hwdec = match settings.hardware_decoding {
                HardwareDecoding::Auto => "auto-safe",
                HardwareDecoding::Off => "no",
            };
            let mpv = &running.mpv;
            let _ = mpv.set_property("hwdec", hwdec);
            let _ = mpv.set_property("force-media-title", media.title.as_str());
            let _ = mpv.set_property("volume", f64::from(media.volume));
            let _ = mpv.set_property("mute", media.muted);
            let _ = mpv.set_property("speed", media.speed);
            let _ = mpv.set_property("pause", media.paused);
            let _ = mpv.set_property("sub-visibility", media.subtitles_visible);
            let _ = mpv.set_property("sub-scale", media.subtitle_scale);
            let _ = mpv.set_property("sub-color", settings.subtitle_color.as_str());
            let _ = mpv.set_property("sub-border-size", settings.subtitle_outline);
            let start_str = if media.start > 0.0 {
                format!("{:.3}", media.start)
            } else {
                "none".to_string()
            };
            let _ = mpv.set_property("start", start_str.as_str());
            mpv.command("loadfile", &[media.url.as_str(), "replace"])
                .map_err(|err| PortError(format!("libmpv loadfile failed: {err}")))?;
            if let Some(sub) = media.subtitle_url.as_deref() {
                let _ = mpv.command("sub-add", &[sub, "select"]);
            }
        }
        Ok(rx)
    }

    async fn command(&self, command: PortCommand) -> Result<(), PortError> {
        if let PortCommand::SetMiniPlayer(mini) = command {
            self.surface.set_mini_player(mini);
            return Ok(());
        }
        if let PortCommand::SetVideoRect(rect) = command {
            self.surface.set_rect(rect);
            return Ok(());
        }
        let guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(running) = guard.as_ref() else {
            return Ok(());
        };
        let mpv = &running.mpv;
        let map_err = |err: libmpv2::Error| PortError(format!("libmpv command failed: {err}"));
        match command {
            PortCommand::Pause(paused) => mpv.set_property("pause", paused).map_err(map_err),
            PortCommand::SeekTo(seconds) => {
                let target = format!("{seconds:.3}");
                mpv.command("seek", &[target.as_str(), "absolute"])
                    .map_err(map_err)
            }
            PortCommand::SeekBy(delta) => {
                let target = format!("{delta:.3}");
                mpv.command("seek", &[target.as_str(), "relative"])
                    .map_err(map_err)
            }
            PortCommand::Volume(vol) => mpv.set_property("volume", f64::from(vol)).map_err(map_err),
            PortCommand::Muted(muted) => mpv.set_property("mute", muted).map_err(map_err),
            PortCommand::Speed(speed) => mpv.set_property("speed", speed).map_err(map_err),
            PortCommand::SubtitlesVisible(visible) => {
                mpv.set_property("sub-visibility", visible).map_err(map_err)
            }
            PortCommand::SubtitleDelay(delay) => {
                mpv.set_property("sub-delay", delay).map_err(map_err)
            }
            PortCommand::SubtitleScale(scale) => {
                mpv.set_property("sub-scale", scale).map_err(map_err)
            }
            PortCommand::AudioDelay(delay) => {
                mpv.set_property("audio-delay", delay).map_err(map_err)
            }
            PortCommand::Unload => mpv.command("stop", &[]).map_err(map_err),
            // Overlay UI in React draws skip offers, countdowns, and seek-bar segment markers.
            PortCommand::Countdown(_) | PortCommand::SkipOffer(_) | PortCommand::Chapters(_) => {
                Ok(())
            }
            PortCommand::SetMiniPlayer(_) | PortCommand::SetVideoRect(_) => Ok(()),
        }
    }

    async fn stop(&self) {
        self.surface.set_visible(false);
        self.surface.set_mini_player(false);
        let guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(running) = guard.as_ref() {
            if let Ok(mut tx) = running.sender.lock() {
                *tx = None;
            }
            let _ = running.mpv.command("stop", &[]);
        }
    }

    async fn quit(&self) {
        self.shutdown();
    }
}
