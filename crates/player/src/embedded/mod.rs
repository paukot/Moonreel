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
use std::time::Duration;

use async_trait::async_trait;
use libmpv2::events::{Event, PropertyData};
use libmpv2::render::{OpenGLInitParams, RenderContext, RenderParam, RenderParamApiType};
use libmpv2::{Format, Mpv, mpv_end_file_reason};
use moonreel_storage::settings::{Backend, HardwareDecoding};
use tokio::sync::{mpsc, watch};
use tokio_util::task::AbortOnDropHandle;

use crate::args;
use crate::port::{Media, PlayerPort, PortCommand, PortError, PortEvent, PortEvents};
use crate::types::{
    BackendInfo, Capabilities, ChapterInfo, MediaStats, TrackInfo, Unavailable, VideoRect,
};

/// How long the host may take to connect the video surface before another player is tried.
const SURFACE_CONNECTS: Duration = Duration::from_secs(5);

/// How long libmpv stays ready after a session. What it keeps, its scripts and its drawing context,
/// is given back then, and the next play makes it anew.
const IDLE: Duration = Duration::from_secs(10 * 60);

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
    pub audio_language: String,
    pub subtitle_language: String,
}

impl Default for EmbeddedSettings {
    fn default() -> Self {
        Self {
            load_mpv_conf: false,
            disabled_reason: None,
            hardware_decoding: HardwareDecoding::Auto,
            subtitle_color: "#FFFFFF".to_string(),
            subtitle_outline: 2.0,
            audio_language: "jpn,ja,jp".to_string(),
            subtitle_language: "eng,en".to_string(),
        }
    }
}

/// Host-implemented video surface that displays frames rendered by libmpv.
pub trait VideoSurface: Send + Sync {
    /// Attaches a `libmpv` render binder to the native OpenGL surface.
    ///
    /// This may finish after the call has returned. The host says how it went with
    /// [`RenderBinder::report`], and no file is loaded before that.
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
    connected: watch::Sender<Option<Result<(), String>>>,
}

impl RenderBinder {
    /// Says whether libmpv can draw on the surface. A binder that is dropped without a word
    /// counts as one that failed.
    pub fn report(&self, result: Result<(), String>) {
        self.connected.send_replace(Some(result));
    }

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

/// What the user changes for one session. The handle outlives it, and would go on with them.
const OF_A_SESSION: [&str; 5] = [
    "loop-file",
    "video-zoom",
    "video-rotate",
    "video-aspect-override",
    "deinterlace",
];

struct Running {
    mpv: Arc<Mpv>,
    surface: watch::Receiver<Option<Result<(), String>>>,
    sender: Arc<Mutex<Option<mpsc::UnboundedSender<PortEvent>>>>,
    pending_subtitles: Arc<Mutex<Vec<(String, &'static str)>>>,
    stop_events: Arc<AtomicBool>,
    event_thread: Option<JoinHandle<()>>,
    /// What the properties of [`OF_A_SESSION`] were before any play.
    began_with: Vec<(&'static str, String)>,
    /// Runs between two sessions, and ends libmpv when it is over.
    idle: Option<AbortOnDropHandle<()>>,
}

/// In-window `libmpv` player back end.
pub struct EmbeddedMpv {
    surface: Arc<dyn VideoSurface>,
    settings: Box<dyn Fn() -> EmbeddedSettings + Send + Sync>,
    state: Arc<Mutex<Option<Running>>>,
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
            state: Arc::new(Mutex::new(None)),
            probed: Mutex::new(None),
        }
    }

    async fn probe_cached(&self) -> Result<String, String> {
        {
            let guard = self
                .probed
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(result) = guard.as_ref() {
                return result.clone();
            }
        }
        let result = tokio::task::spawn_blocking(probe_libmpv)
            .await
            .unwrap_or_else(|err| Err(format!("libmpv probe task failed: {err}")));
        let mut guard = self
            .probed
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = Some(result.clone());
        result
    }

    fn ensure_started(&self) -> Result<(), PortError> {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(running) = guard.as_mut() {
            running.idle = None;
            return Ok(());
        }
        let settings = (self.settings)();
        if let Some(reason) = settings.disabled_reason {
            return Err(PortError(format!("embedded player disabled: {reason}")));
        }

        let mpv = Arc::new(
            Mpv::with_initializer(|init| {
                init.set_property("vo", "libmpv")?;
                init.set_property("video-sync", "audio")?;
                init.set_property("icc-profile-auto", "no")?;
                init.set_property("target-prim", "bt.709")?;
                init.set_property("target-trc", "srgb")?;
                init.set_property("config", if settings.load_mpv_conf { "yes" } else { "no" })?;
                init.set_property("osc", "no")?;
                init.set_property("input-default-bindings", "no")?;
                init.set_property("input-vo-keyboard", "no")?;
                init.set_property("cursor-autohide", "no")?;
                // The last frame stays, and "the end" is told by `eof-reached`: no `end-file` comes.
                init.set_property("keep-open", "yes")?;
                init.set_property("keep-open-pause", "no")?;
                init.set_property("idle", "yes")?;
                init.set_property("ytdl", "no")?;
                init.set_property("sub-auto", "no")?;
                init.set_property("audio-client-name", "Moonreel")?;
                Ok(())
            })
            .map_err(|err| PortError(format!("libmpv initialization failed: {err}")))?,
        );
        // libmpv hands out a frame 50 ms early and holds whoever draws it until its time. Here that
        // is GTK's main thread, which every click and key goes through: at 24 frames a second it
        // would do nothing but wait. Set after the start, so that an `mpv.conf` does not bring it back.
        mpv.set_property("video-timing-offset", 0.0)
            .map_err(|err| PortError(format!("libmpv refused the frame timing: {err}")))?;

        let began_with = OF_A_SESSION
            .into_iter()
            .filter_map(|name| Some((name, mpv.get_property::<String>(name).ok()?)))
            .collect();

        let (connected, surface) = watch::channel(None);
        let binder = RenderBinder {
            mpv: mpv.clone(),
            connected,
        };
        if let Err(err) = self.surface.attach(binder) {
            return Err(PortError(format!("video surface attach failed: {err}")));
        }

        let events_client = match mpv.create_client(Some("moonreel-events")) {
            Ok(client) => client,
            Err(err) => {
                self.surface.detach();
                return Err(PortError(format!("libmpv event client failed: {err}")));
            }
        };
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
        observe("aid", Format::String, 9);
        observe("sid", Format::String, 10);
        observe("sub-delay", Format::Double, 11);
        observe("sub-scale", Format::Double, 12);
        observe("audio-delay", Format::Double, 13);
        observe("loop-file", Format::String, 14);
        observe("deinterlace", Format::Flag, 15);
        observe("video-zoom", Format::Double, 16);
        observe("video-rotate", Format::Int64, 17);
        observe("hwdec-current", Format::String, 18);
        observe("eof-reached", Format::Flag, 19);

        let sender: Arc<Mutex<Option<mpsc::UnboundedSender<PortEvent>>>> =
            Arc::new(Mutex::new(None));
        let pending_subtitles: Arc<Mutex<Vec<(String, &'static str)>>> =
            Arc::new(Mutex::new(Vec::new()));
        let stop_events = Arc::new(AtomicBool::new(false));
        let thread_sender = sender.clone();
        let thread_pending_subs = pending_subtitles.clone();
        let thread_stop = stop_events.clone();

        let event_thread = match std::thread::Builder::new()
            .name("moonreel-libmpv-events".to_string())
            .spawn(move || {
                drain_events(
                    events_client,
                    thread_sender,
                    thread_pending_subs,
                    thread_stop,
                );
            }) {
            Ok(handle) => handle,
            Err(err) => {
                self.surface.detach();
                return Err(PortError(format!(
                    "failed to spawn libmpv event thread: {err}"
                )));
            }
        };

        *guard = Some(Running {
            mpv,
            surface,
            sender,
            pending_subtitles,
            stop_events,
            event_thread: Some(event_thread),
            began_with,
            idle: None,
        });
        Ok(())
    }

    /// Waits until libmpv can draw. A file that is loaded earlier plays without a picture, or, with
    /// libmpv 0.37, not at all.
    async fn surface_connected(&self) -> Result<(), PortError> {
        let mut surface = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .map(|running| running.surface.clone())
            .ok_or_else(|| PortError("embedded player not running".to_string()))?;
        let answer = tokio::time::timeout(SURFACE_CONNECTS, surface.wait_for(Option::is_some))
            .await
            .map_err(|_| PortError("the video surface did not connect in time".to_string()))?
            .map_err(|_| PortError("the video surface was given up".to_string()))?;
        match answer.as_ref() {
            Some(Err(err)) => Err(PortError(format!("video surface failed: {err}"))),
            _ => Ok(()),
        }
    }

    fn take_running(&self) -> Option<Running> {
        self.surface.set_visible(false);
        self.surface.detach();
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
    }

    fn shutdown(&self) {
        if let Some(running) = self.take_running() {
            stop_running(running);
        }
    }
}

async fn end_when_idle(state: Arc<Mutex<Option<Running>>>, surface: Arc<dyn VideoSurface>) {
    tokio::time::sleep(IDLE).await;
    let running = {
        let mut state = state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // A play may have come first, and only then found this timer to stop.
        if state.as_ref().is_none_or(|running| running.idle.is_none()) {
            return;
        }
        // While the state is held, so that the surface of the next libmpv comes after it.
        surface.detach();
        state.take()
    };
    if let Some(running) = running {
        tracing::info!("the player in the window was idle for long enough");
        // Dropping it stops this task at the next wait, so there is none.
        tokio::task::spawn_blocking(move || stop_running(running));
    }
}

fn stop_running(mut running: Running) {
    running.stop_events.store(true, Ordering::SeqCst);
    if let Ok(mut tx) = running.sender.lock() {
        *tx = None;
    }
    let _ = running.mpv.command("quit", &[]);
    if let Some(handle) = running.event_thread.take() {
        let _ = handle.join();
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

fn read_tracks(mpv: &Mpv) -> Vec<TrackInfo> {
    let count = mpv.get_property::<i64>("track-list/count").unwrap_or(0);
    let mut tracks = Vec::new();
    for i in 0..count.max(0) {
        let Ok(kind) = mpv.get_property::<String>(&format!("track-list/{i}/type")) else {
            continue;
        };
        let Ok(id) = mpv.get_property::<i64>(&format!("track-list/{i}/id")) else {
            continue;
        };
        let title = mpv
            .get_property::<String>(&format!("track-list/{i}/title"))
            .ok()
            .filter(|s| !s.is_empty());
        let lang = mpv
            .get_property::<String>(&format!("track-list/{i}/lang"))
            .ok()
            .filter(|s| !s.is_empty());
        let codec = mpv
            .get_property::<String>(&format!("track-list/{i}/codec"))
            .ok()
            .filter(|s| !s.is_empty());
        let selected = mpv
            .get_property::<bool>(&format!("track-list/{i}/selected"))
            .unwrap_or(false);
        tracks.push(TrackInfo {
            id,
            kind,
            title,
            lang,
            codec,
            selected,
        });
    }
    tracks
}

fn read_chapters(mpv: &Mpv) -> Vec<ChapterInfo> {
    let count = mpv.get_property::<i64>("chapter-list/count").unwrap_or(0);
    let mut chapters = Vec::new();
    for i in 0..count.max(0) {
        let time = mpv
            .get_property::<f64>(&format!("chapter-list/{i}/time"))
            .unwrap_or(0.0);
        let title = mpv
            .get_property::<String>(&format!("chapter-list/{i}/title"))
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Chapter {}", i + 1));
        chapters.push(ChapterInfo {
            index: i as usize,
            title,
            time,
        });
    }
    chapters
}

fn read_stats(mpv: &Mpv) -> MediaStats {
    MediaStats {
        width: mpv.get_property::<i64>("video-params/w").ok(),
        height: mpv.get_property::<i64>("video-params/h").ok(),
        video_codec: mpv
            .get_property::<String>("video-codec")
            .ok()
            .filter(|s| !s.is_empty()),
        audio_codec: mpv
            .get_property::<String>("audio-codec-name")
            .ok()
            .filter(|s| !s.is_empty()),
        fps: mpv
            .get_property::<f64>("estimated-vf-fps")
            .ok()
            .filter(|f| *f > 0.0),
        hwdec: mpv
            .get_property::<String>("hwdec-current")
            .ok()
            .filter(|s| !s.is_empty() && s != "no"),
        dropped_frames: mpv.get_property::<i64>("frame-drop-count").ok(),
    }
}

fn next_screenshot_path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_PICTURES_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(std::path::PathBuf::from)
                .map(|h| h.join("Pictures"))
        })
        .unwrap_or_else(std::env::temp_dir)
        .join("Moonreel");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs();
    let millis = now.subsec_millis();
    base.join(format!("moonreel-{secs}-{millis:03}.png"))
}

fn drain_events(
    client: Mpv,
    sender: Arc<Mutex<Option<mpsc::UnboundedSender<PortEvent>>>>,
    pending_subtitles: Arc<Mutex<Vec<(String, &'static str)>>>,
    stop: Arc<AtomicBool>,
) {
    // Whether the file has shown a picture. What jumps before that is only the start position.
    let mut shown = false;
    let mut seeking = false;
    while !stop.load(Ordering::Relaxed) {
        let Some(next) = client.wait_event(0.25) else {
            continue;
        };
        match next {
            Ok(Event::Shutdown) => {
                emit(&sender, PortEvent::Closed);
                break;
            }
            Ok(Event::StartFile) => (shown, seeking) = (false, false),
            Ok(Event::FileLoaded) => {
                // Load queued external/sidecar subtitles only after libmpv has finished
                // initializing the new file so `sub-add` never races with `loadfile`.
                let queued = pending_subtitles
                    .lock()
                    .map(|mut slot| std::mem::take(&mut *slot))
                    .unwrap_or_default();
                for (sub, mode) in queued {
                    if let Err(err) = client.command("sub-add", &[sub.as_str(), mode]) {
                        tracing::debug!(%err, path = %sub, "failed to attach queued subtitle");
                    }
                }
                emit(&sender, PortEvent::Loaded);
                emit(&sender, PortEvent::TracksChanged(read_tracks(&client)));
                emit(&sender, PortEvent::ChaptersChanged(read_chapters(&client)));
                emit(&sender, PortEvent::StatsUpdated(read_stats(&client)));
            }
            Ok(Event::Seek) if shown => {
                seeking = true;
                emit(&sender, PortEvent::Seeking);
            }
            Ok(Event::PlaybackRestart) => {
                shown = true;
                if std::mem::take(&mut seeking)
                    && let Ok(pos) = client.get_property::<f64>("time-pos")
                {
                    emit(&sender, PortEvent::Seeked(pos));
                }
                emit(&sender, PortEvent::StatsUpdated(read_stats(&client)));
            }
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
                ("eof-reached", PropertyData::Flag(true)) => emit(&sender, PortEvent::EndOfFile),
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
                ("aid" | "sid", _) => {
                    emit(&sender, PortEvent::TracksChanged(read_tracks(&client)));
                }
                ("sub-delay", PropertyData::Double(delay)) => {
                    emit(&sender, PortEvent::SubtitleDelay(delay));
                }
                ("sub-scale", PropertyData::Double(scale)) => {
                    emit(&sender, PortEvent::SubtitleScale(scale));
                }
                ("audio-delay", PropertyData::Double(delay)) => {
                    emit(&sender, PortEvent::AudioDelay(delay));
                }
                ("loop-file", PropertyData::Str(val)) => {
                    emit(&sender, PortEvent::LoopFile(val == "inf" || val == "yes"));
                }
                ("deinterlace", PropertyData::Flag(on)) => {
                    emit(&sender, PortEvent::Deinterlace(on));
                }
                ("video-zoom", PropertyData::Double(zoom)) => {
                    emit(&sender, PortEvent::VideoZoom(zoom));
                }
                ("video-rotate", PropertyData::Int64(deg)) => {
                    emit(&sender, PortEvent::VideoRotate(deg));
                }
                ("hwdec-current", PropertyData::Str(val)) => {
                    emit(
                        &sender,
                        PortEvent::HwdecActive(!val.is_empty() && val != "no"),
                    );
                    emit(&sender, PortEvent::StatsUpdated(read_stats(&client)));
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
        match self.probe_cached().await {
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
        self.ensure_started()?;
        // The GtkGLArea is realized when it is shown, which libmpv's RenderContext needs. Not
        // before the start: the end of an idle libmpv hides it.
        self.surface.set_visible(true);
        if let Err(err) = self.surface_connected().await {
            // The next try starts afresh, and another player does not play behind a hole in the page.
            self.quit().await;
            return Err(err);
        }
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
            for (name, value) in args::mpv_options(&media).properties {
                // The subtitle files are added once the file has loaded.
                if let Some(value) = value.filter(|_| name != "sub-files") {
                    let _ = mpv.set_property(name, args::text(&value).as_str());
                }
            }
            // The points of the last file mean nothing in this one.
            let _ = mpv.set_property("ab-loop-a", "no");
            let _ = mpv.set_property("ab-loop-b", "no");
            let _ = mpv.set_property("sub-color", settings.subtitle_color.as_str());
            let _ = mpv.set_property("sub-border-size", settings.subtitle_outline);
            for (name, languages) in [
                ("alang", &settings.audio_language),
                ("slang", &settings.subtitle_language),
            ] {
                // Without one of Moonreel's, that of the user's own mpv.conf counts.
                if !languages.trim().is_empty() || !settings.load_mpv_conf {
                    let _ = mpv.set_property(name, languages.trim());
                }
            }
            if let Ok(mut pending) = running.pending_subtitles.lock() {
                pending.clear();
                if let Some(sub) = media.subtitle_url.as_deref() {
                    pending.push((sub.to_string(), "select"));
                }
                for extra_sub in &media.extra_subtitles {
                    pending.push((extra_sub.clone(), "auto"));
                }
            }
            mpv.command("loadfile", &[media.url.as_str(), "replace"])
                .map_err(|err| PortError(format!("libmpv loadfile failed: {err}")))?;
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
        let (mpv, sender) = {
            let guard = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let Some(running) = guard.as_ref() else {
                return Ok(());
            };
            (running.mpv.clone(), running.sender.clone())
        };
        let mpv = &mpv;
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
            PortCommand::SetAudioTrack(id) => match id {
                Some(id) => mpv.set_property("aid", id).map_err(map_err),
                None => mpv.set_property("aid", "no").map_err(map_err),
            },
            PortCommand::SetSubtitleTrack(id) => match id {
                Some(id) => {
                    let _ = mpv.set_property("sub-visibility", true);
                    mpv.set_property("sid", id).map_err(map_err)
                }
                None => mpv.set_property("sid", "no").map_err(map_err),
            },
            PortCommand::FrameStep => mpv.command("frame-step", &[]).map_err(map_err),
            PortCommand::FrameBackStep => mpv.command("frame-back-step", &[]).map_err(map_err),
            PortCommand::SetLoopFile(on) => mpv
                .set_property("loop-file", if on { "inf" } else { "no" })
                .map_err(map_err),
            PortCommand::AbLoop => mpv.command("ab-loop", &[]).map_err(map_err),
            PortCommand::SetAspectRatio(ratio) => {
                mpv.set_property("video-aspect-override", ratio.as_str())
                    .map_err(map_err)?;
                emit(&sender, PortEvent::AspectRatio(ratio));
                Ok(())
            }
            PortCommand::SetVideoZoom(zoom) => mpv
                .set_property("video-zoom", zoom.clamp(-1.0, 2.0))
                .map_err(map_err),
            PortCommand::SetVideoRotate(deg) => {
                let normalized = deg.rem_euclid(360);
                mpv.set_property("video-rotate", normalized)
                    .map_err(map_err)
            }
            PortCommand::SetDeinterlace(on) => mpv
                .set_property("deinterlace", if on { "yes" } else { "no" })
                .map_err(map_err),
            PortCommand::SetHardwareDecoding(on) => mpv
                .set_property("hwdec", if on { "auto-safe" } else { "no" })
                .map_err(map_err),
            PortCommand::Screenshot => {
                let mpv = mpv.clone();
                let sender = sender.clone();
                tokio::task::spawn_blocking(move || {
                    let path = next_screenshot_path();
                    if let Some(parent) = path.parent()
                        && let Err(err) = std::fs::create_dir_all(parent)
                    {
                        tracing::warn!(%err, path = %parent.display(), "could not create screenshot directory");
                    }
                    let path_str = path.to_string_lossy().into_owned();
                    mpv.command("screenshot-to-file", &[path_str.as_str(), "subtitles"])
                        .map_err(|err| PortError(format!("libmpv command failed: {err}")))?;
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&path_str)
                        .to_string();
                    emit(&sender, PortEvent::ScreenshotSaved(name));
                    Ok(())
                })
                .await
                .map_err(|err| PortError(format!("screenshot task failed: {err}")))?
            }
            PortCommand::RefreshStats => {
                emit(&sender, PortEvent::StatsUpdated(read_stats(mpv)));
                Ok(())
            }
            PortCommand::AddSubtitleFile(path) => {
                mpv.command("sub-add", &[path.as_str(), "select"])
                    .map_err(map_err)?;
                emit(&sender, PortEvent::TracksChanged(read_tracks(mpv)));
                Ok(())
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
        self.surface.set_rect(None);
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(running) = guard.as_mut() {
            if let Ok(mut tx) = running.sender.lock() {
                *tx = None;
            }
            let _ = running.mpv.command("stop", &[]);
            for (name, value) in &running.began_with {
                let _ = running.mpv.set_property(name, value.as_str());
            }
            running.idle = Some(AbortOnDropHandle::new(tokio::spawn(end_when_idle(
                self.state.clone(),
                self.surface.clone(),
            ))));
        }
    }

    async fn quit(&self) {
        if let Some(running) = self.take_running() {
            let _ = tokio::task::spawn_blocking(move || stop_running(running)).await;
        }
    }
}

#[cfg(test)]
mod timing_test;
