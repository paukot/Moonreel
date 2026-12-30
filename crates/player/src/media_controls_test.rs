// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;
use std::time::Duration;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use souvlaki::{MediaControlEvent, MediaMetadata, MediaPlayback, MediaPosition, SeekDirection};

use super::{MediaKey, NowPlaying, Panel, Shown, address_of, key_of, length, now_playing};
use crate::types::{Capabilities, PlayerSnapshot, PlayerState, StartAt};
use moonreel_storage::settings::Backend;

fn snapshot() -> PlayerSnapshot {
    PlayerSnapshot {
        session_id: 1,
        backend: Backend::Mpv,
        capabilities: Capabilities {
            control: true,
            ..Capabilities::default()
        },
        state: PlayerState::Playing,
        anilist_id: Some(AnilistId(7)),
        title: "Big Show".into(),
        episode: EpisodeNumber("2".into()),
        mode: Mode::Sub,
        is_local_file: false,
        position: 42.0,
        duration: Some(100.0),
        buffered_until: None,
        paused: false,
        volume: 80,
        muted: false,
        speed: 1.0,
        subtitles_available: false,
        subtitles_visible: true,
        quality: "1080p".into(),
        qualities: Vec::new(),
        quality_fallback: false,
        quality_wanted: QualityPref::Best,
        start: StartAt::Seconds(42.0),
        next_offer: None,
        asks_if_watched: false,
        segments: Vec::new(),
        skip_offer: None,
        offer_due: None,
        has_next: false,
        has_previous: false,
        range: None,
        queue: Vec::new(),
        sleep: None,
        ending: None,
        error: None,
        tracks: Vec::new(),
        chapters: Vec::new(),
        audio_delay: 0.0,
        subtitle_delay: 0.0,
        subtitle_scale: 1.0,
        loop_file: false,
        deinterlace: false,
        hwdec_active: false,
        aspect_ratio: "-1".into(),
        video_zoom: 0.0,
        video_rotate: 0,
        stats: None,
    }
}

/// Writes down what it is told, and refuses what it is made to.
#[derive(Default)]
struct FakePanel {
    told: Vec<String>,
    refuses_posters: bool,
    /// So many positions are refused before one is taken.
    refuses_positions: u8,
}

impl Panel for FakePanel {
    fn metadata(&mut self, metadata: MediaMetadata<'_>) -> Result<(), String> {
        let title = metadata.title.unwrap_or("-");
        let has_cover = metadata.cover_url.is_some();
        self.told
            .push(format!("metadata {title}, cover {has_cover}"));
        match has_cover && self.refuses_posters {
            true => Err("no such file".into()),
            false => Ok(()),
        }
    }

    fn playback(&mut self, playback: MediaPlayback) -> Result<(), String> {
        self.told.push(match playback {
            MediaPlayback::Playing { progress } | MediaPlayback::Paused { progress } => {
                format!("at {}", progress.map_or(0, |of| of.0.as_secs()))
            }
            MediaPlayback::Stopped => "stopped".into(),
        });
        let refused = self.refuses_positions > 0;
        self.refuses_positions = self.refuses_positions.saturating_sub(1);
        match refused {
            true => Err("busy".into()),
            false => Ok(()),
        }
    }

    fn volume(&mut self, _: f64) -> Result<(), String> {
        Ok(())
    }
}

/// The temporary folder, because the address of a poster needs a whole path.
fn playing_at(position: f64) -> NowPlaying {
    let poster = std::env::temp_dir().join("poster");
    NowPlaying {
        position,
        ..now_playing(&snapshot(), Some(&poster)).unwrap()
    }
}

#[test]
fn a_refused_poster_is_left_out_and_the_rest_is_told() {
    let mut shown = Shown::new(FakePanel {
        refuses_posters: true,
        ..FakePanel::default()
    });

    shown.publish(playing_at(1.0), &|| None);

    assert_eq!(
        shown.controls.told,
        [
            "metadata Big Show, cover true",
            "metadata Big Show, cover false",
            "at 1"
        ]
    );
}

#[test]
fn a_refused_update_does_not_end_the_ones_that_follow() {
    let mut shown = Shown::new(FakePanel {
        refuses_positions: 1,
        ..FakePanel::default()
    });
    shown.publish(playing_at(1.0), &|| None);
    shown.controls.told.clear();

    shown.publish(playing_at(2.0), &|| None);

    assert_eq!(shown.controls.told, ["at 2"]);
}

#[test]
fn what_is_over_is_said_to_be_stopped_and_without_metadata() {
    let mut shown = Shown::new(FakePanel::default());
    shown.publish(playing_at(1.0), &|| None);
    shown.controls.told.clear();

    shown.clear();

    assert_eq!(shown.controls.told, ["stopped", "metadata -, cover false"]);
}

#[test]
fn a_controlled_session_is_shown() {
    let now = now_playing(&snapshot(), Some(Path::new("poster"))).unwrap();

    assert_eq!((&*now.title, &*now.episode.0), ("Big Show", "2"));
    assert_eq!(now.cover.as_deref(), Some(Path::new("poster")));
    assert_eq!((now.position, now.duration), (42.0, Some(100.0)));
    assert!(now.playing);
    assert_eq!(now.volume, 80);
}

#[test]
fn nothing_is_shown_of_a_session_that_is_over_or_not_controlled() {
    for state in [PlayerState::Idle, PlayerState::Error] {
        let over = PlayerSnapshot {
            state,
            ..snapshot()
        };
        assert_eq!(now_playing(&over, None), None, "{state:?}");
    }
    let launched = PlayerSnapshot {
        capabilities: Capabilities::default(),
        ..snapshot()
    };
    assert_eq!(now_playing(&launched, None), None);
}

#[test]
fn it_shows_as_playing_while_it_is_on_its_way() {
    use PlayerState::{Buffering, Ended, Loading, Paused, Playing, Resolving};
    for (state, paused, expected) in [
        (Playing, false, true),
        (Buffering, false, true),
        (Resolving, false, true),
        (Loading, false, true),
        (Loading, true, false),
        (Paused, true, false),
        // The countdown to the next episode.
        (Ended, false, false),
    ] {
        let one = PlayerSnapshot {
            state,
            paused,
            ..snapshot()
        };
        let playing = now_playing(&one, None).map(|now| now.playing);
        assert_eq!(playing, Some(expected), "{state:?}, paused: {paused}");
    }
}

#[test]
fn what_the_system_sends_becomes_a_key() {
    use MediaControlEvent as Event;
    let ten = Duration::from_secs(10);
    for (event, expected) in [
        (Event::Play, Some(MediaKey::Play)),
        (Event::Pause, Some(MediaKey::Pause)),
        (Event::Toggle, Some(MediaKey::Toggle)),
        (Event::Next, Some(MediaKey::Next)),
        (Event::Previous, Some(MediaKey::Previous)),
        (Event::Stop, Some(MediaKey::Stop)),
        (
            Event::Seek(SeekDirection::Backward),
            Some(MediaKey::SeekBack),
        ),
        (
            Event::SeekBy(SeekDirection::Backward, ten),
            Some(MediaKey::SeekBy(-10.0)),
        ),
        (
            Event::SetPosition(MediaPosition(ten)),
            Some(MediaKey::SeekTo(10.0)),
        ),
        (Event::SetVolume(0.5), Some(MediaKey::Volume(50))),
        (Event::SetVolume(7.0), Some(MediaKey::Volume(100))),
        (Event::Raise, None),
        (Event::Quit, None),
    ] {
        assert_eq!(key_of(&event), expected, "{event:?}");
    }
}

#[test]
fn only_a_length_of_time_is_passed_on() {
    assert_eq!(length(1.5), Some(Duration::from_millis(1500)));
    for no_length in [-1.0, f64::NAN] {
        assert_eq!(length(no_length), None, "{no_length}");
    }
    assert!(length(f64::INFINITY).is_some());
}

#[test]
fn a_file_is_named_as_an_address() {
    let file = Path::new("/a folder/ab/1f#?");

    assert_eq!(
        address_of(file).as_deref(),
        Some("file:///a%20folder/ab/1f%23%3F")
    );
}
