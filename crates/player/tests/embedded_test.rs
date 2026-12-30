// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the in-window `libmpv` back end (`crates/player/src/embedded`).

use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Waker};
use std::time::Duration;

use moonreel_player::Unavailable;
use moonreel_player::embedded::{
    EmbeddedMpv, EmbeddedSettings, NoopSurface, RenderBinder, VideoSurface, probe_libmpv,
};
use moonreel_player::port::{Media, PlayerPort, PortCommand, PortEvent, PortEvents};
use moonreel_storage::settings::Backend;

struct SpySurface {
    attached: AtomicBool,
    visible: AtomicBool,
    mini: AtomicBool,
    detached: AtomicBool,
    binder: Mutex<Option<RenderBinder>>,
}

impl SpySurface {
    fn new() -> Self {
        Self {
            attached: AtomicBool::new(false),
            visible: AtomicBool::new(false),
            mini: AtomicBool::new(false),
            detached: AtomicBool::new(false),
            binder: Mutex::new(None),
        }
    }

    /// What the host does once its main thread has come to it.
    fn report(&self, result: Result<(), String>) {
        let binder = self.binder.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(binder) = binder.as_ref() {
            binder.report(result);
        }
    }
}

impl VideoSurface for SpySurface {
    fn attach(&self, binder: RenderBinder) -> Result<(), String> {
        *self.binder.lock().unwrap_or_else(PoisonError::into_inner) = Some(binder);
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
        *self.binder.lock().unwrap_or_else(PoisonError::into_inner) = None;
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

/// True when the work cannot go on by itself.
fn waits<T>(work: &mut Pin<Box<dyn Future<Output = T> + Send + '_>>) -> bool {
    let mut context = Context::from_waker(Waker::noop());
    work.as_mut().poll(&mut context).is_pending()
}

fn media() -> Media {
    Media {
        url: "/nonexistent/test.mkv".into(),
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
        subtitle_delay: 0.0,
        audio_delay: 0.0,
    }
}

#[tokio::test]
async fn a_file_waits_for_the_surface() {
    let surface = Arc::new(SpySurface::new());
    let port = EmbeddedMpv::new(surface.clone(), Box::new(EmbeddedSettings::default));

    let mut load = port.load(media());
    assert!(
        waits(&mut load),
        "the file was loaded before libmpv could draw"
    );
    assert!(surface.attached.load(Ordering::SeqCst));
    assert!(surface.visible.load(Ordering::SeqCst));

    surface.report(Ok(()));
    load.await.expect("the file is loaded");

    // The surface stays connected, so a second file has nothing to wait for.
    port.stop().await;
    port.load(media()).await.expect("the next file is loaded");
    port.quit().await;
}

#[tokio::test]
async fn a_surface_that_fails_fails_the_start_and_is_tried_anew() {
    let surface = Arc::new(SpySurface::new());
    let port = EmbeddedMpv::new(surface.clone(), Box::new(EmbeddedSettings::default));

    let mut load = port.load(media());
    assert!(waits(&mut load));
    surface.report(Err("no OpenGL".to_string()));
    let error = load.await.expect_err("the start fails");
    assert!(error.to_string().contains("no OpenGL"), "{error}");
    assert!(!surface.visible.load(Ordering::SeqCst));
    assert!(surface.detached.load(Ordering::SeqCst));

    let mut again = port.load(media());
    assert!(waits(&mut again));
    surface.report(Ok(()));
    again.await.expect("the second try starts");
    port.quit().await;
}

#[tokio::test(start_paused = true)]
async fn a_surface_that_never_answers_fails_the_start() {
    let surface = Arc::new(SpySurface::new());
    let port = EmbeddedMpv::new(surface.clone(), Box::new(EmbeddedSettings::default));

    port.load(media()).await.expect_err("the start fails");
    assert!(!surface.visible.load(Ordering::SeqCst));
}

const IDLE: Duration = Duration::from_secs(10 * 60);

#[tokio::test(start_paused = true)]
async fn an_idle_player_is_given_up_and_made_anew() {
    let surface = Arc::new(SpySurface::new());
    let port = EmbeddedMpv::new(surface.clone(), Box::new(EmbeddedSettings::default));
    let mut load = port.load(media());
    assert!(waits(&mut load));
    surface.report(Ok(()));
    load.await.expect("the file is loaded");

    // The next play stops the time.
    port.stop().await;
    tokio::time::sleep(IDLE / 2).await;
    port.load(media()).await.expect("the next file is loaded");
    tokio::time::sleep(IDLE).await;
    assert!(!surface.detached.load(Ordering::SeqCst));

    port.stop().await;
    tokio::time::sleep(IDLE + Duration::from_secs(1)).await;
    assert!(surface.detached.load(Ordering::SeqCst));

    let mut again = port.load(media());
    assert!(waits(&mut again), "the surface is connected anew");
    assert!(surface.visible.load(Ordering::SeqCst));
    surface.report(Ok(()));
    again.await.expect("it plays again");
    port.quit().await;
}

async fn hears(events: &mut PortEvents, wanted: &PortEvent) -> bool {
    let heard = async {
        while let Some(event) = events.recv().await {
            if event == *wanted {
                return true;
            }
        }
        false
    };
    let heard = tokio::time::timeout(Duration::from_secs(20), heard);
    heard.await.unwrap_or(false)
}

#[tokio::test]
async fn what_one_session_changed_is_gone_in_the_next() {
    let surface = Arc::new(SpySurface::new());
    let port = EmbeddedMpv::new(surface.clone(), Box::new(EmbeddedSettings::default));
    let mut load = port.load(media());
    assert!(waits(&mut load));
    surface.report(Ok(()));
    let mut events = load.await.expect("the file is loaded");

    // Each of them is a change only when it was taken back.
    for _ in 0..2 {
        // libmpv goes round its properties and leaves out what changed and changed back between
        // two visits. The second of these comes a full round after the first.
        for volume in [55, 56] {
            let told = PortEvent::Volume(volume);
            port.command(PortCommand::Volume(volume))
                .await
                .expect("libmpv takes it");
            assert!(hears(&mut events, &told).await, "{told:?} is not told");
        }
        for (command, told) in [
            (PortCommand::SetLoopFile(true), PortEvent::LoopFile(true)),
            (PortCommand::SetVideoZoom(0.5), PortEvent::VideoZoom(0.5)),
            (PortCommand::SetVideoRotate(90), PortEvent::VideoRotate(90)),
            (
                PortCommand::SetDeinterlace(true),
                PortEvent::Deinterlace(true),
            ),
            (PortCommand::AudioDelay(0.25), PortEvent::AudioDelay(0.25)),
        ] {
            port.command(command).await.expect("libmpv takes it");
            assert!(hears(&mut events, &told).await, "{told:?} is not told");
        }
        port.stop().await;
        events = port.load(media()).await.expect("the next file is loaded");
    }
    port.quit().await;
}
