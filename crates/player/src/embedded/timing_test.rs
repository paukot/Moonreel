// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

/// The page and its controls live on the thread that draws, so a frame that waits there for its
/// time holds them up: with libmpv's own 50 ms, all the time while something plays.
#[test]
fn drawing_a_frame_does_not_wait_for_its_time() {
    let port = EmbeddedMpv::new(Arc::new(NoopSurface), Box::new(EmbeddedSettings::default));
    port.ensure_started().expect("libmpv starts");

    let state = port.state.lock().expect("nothing panicked with it");
    let mpv = &state.as_ref().expect("it runs").mpv;
    let ahead: f64 = mpv
        .get_property("video-timing-offset")
        .expect("libmpv knows it");
    assert_eq!(ahead, 0.0);
}
