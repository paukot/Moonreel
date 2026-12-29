// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the in-window `libmpv` back end (`crates/player/src/embedded`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use moonreel_player::Unavailable;
use moonreel_player::embedded::{
    EmbeddedMpv, EmbeddedSettings, NoopSurface, RenderBinder, VideoSurface, probe_libmpv,
};
use moonreel_player::port::{PlayerPort, PortCommand};
use moonreel_storage::settings::Backend;

struct SpySurface {
    attached: AtomicBool,
    visible: AtomicBool,
    mini: AtomicBool,
    detached: AtomicBool,
}

impl SpySurface {
    fn new() -> Self {
        Self {
            attached: AtomicBool::new(false),
            visible: AtomicBool::new(false),
            mini: AtomicBool::new(false),
            detached: AtomicBool::new(false),
        }
    }
}

impl VideoSurface for SpySurface {
    fn attach(&self, _binder: RenderBinder) -> Result<(), String> {
        self.attached.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn set_visible(&self, visible: bool) {
        self.visible.store(visible, Ordering::SeqCst);
    }

    fn set_mini_player(&self, mini: bool) {
        self.mini.store(mini, Ordering::SeqCst);
    }

    fn set_rect(&self, _rect: Option<moonreel_player::VideoRect>) {}

    fn detach(&self) {
        self.detached.store(true, Ordering::SeqCst);
    }
}

#[test]
fn probe_libmpv_succeeds_on_host_with_libmpv() {
    let version = probe_libmpv().expect("libmpv should initialize with vo=libmpv");
    assert!(!version.is_empty());
}

#[tokio::test]
async fn reports_init_failed_when_disabled_by_crash_guard() {
    let port = EmbeddedMpv::new(
        Arc::new(NoopSurface),
        Box::new(|| EmbeddedSettings {
            load_mpv_conf: false,
            disabled_reason: Some("previous driver crash".to_string()),
            ..EmbeddedSettings::default()
        }),
    );

    let info = port.info().await;
    assert_eq!(info.backend, Backend::Embedded);
    assert!(!info.available);
    assert_eq!(info.reason, Some(Unavailable::InitFailed));
}

#[tokio::test]
async fn advertises_overlay_and_mini_player_capabilities() {
    let surface = Arc::new(SpySurface::new());
    let port = EmbeddedMpv::new(surface.clone(), Box::new(EmbeddedSettings::default));

    let caps = port.capabilities();
    assert!(caps.control);
    assert!(caps.overlay_ui);
    assert!(caps.mini_player);
    assert!(!caps.quality_switch);

    let info = port.info().await;
    assert!(info.available);
    assert!(info.version.is_some());

    port.command(PortCommand::SetMiniPlayer(true))
        .await
        .expect("mini-player toggle succeeds");
    assert!(surface.mini.load(Ordering::SeqCst));

    port.stop().await;
    assert!(!surface.visible.load(Ordering::SeqCst));
    assert!(!surface.mini.load(Ordering::SeqCst));

    port.quit().await;
    assert!(surface.detached.load(Ordering::SeqCst));
}

#[tokio::test]
async fn load_initializes_real_libmpv_without_error() {
    let surface = Arc::new(SpySurface::new());
    let port = EmbeddedMpv::new(surface.clone(), Box::new(EmbeddedSettings::default));
    let media = moonreel_player::port::Media {
        url: "/nonexistent/test.mkv".into(),
        is_file: true,
        hls: false,
        referer: None,
        origin: None,
        audio_url: None,
        subtitle_url: None,
        extra_subtitles: Vec::new(),
        title: "Test".into(),
        show: "Test".into(),
        episode: "1".into(),
        start: 0.0,
        volume: 80,
        muted: false,
        speed: 1.0,
        paused: true,
        subtitles_visible: true,
        subtitle_scale: 1.0,
    };

    let result = port.load(media).await;
    assert!(result.is_ok(), "EmbeddedMpv::load failed: {result:?}");
    assert!(surface.attached.load(Ordering::SeqCst));
    assert!(surface.visible.load(Ordering::SeqCst));
    port.quit().await;
}
