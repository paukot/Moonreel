// SPDX-License-Identifier: GPL-3.0-or-later

//! Session state structures, skip tracking, and phase transitions.

use super::*;

pub(super) struct Source {
    pub(super) file: LocalFile,
    pub(super) list: Vec<EpisodeNumber>,
    /// How the show is played. None when the session knows already.
    pub(super) playback: Option<ShowPlayback>,
}

pub(super) enum Phase {
    Resolving(Work<Result<Source, CommandError>>),
    /// The work is there until the player has taken the file.
    Loading(Option<Work<Result<Started, CommandError>>>),
    Playing,
    /// Without an offer the episode list is still awaited.
    Ended(Option<Offer>),
    /// The user is asked whether the episode was watched. No answer by then means no.
    Asking(Instant),
}

/// What an episode is followed by.
#[derive(Clone)]
pub(super) enum Next {
    /// Another one of the show that plays.
    Episode(EpisodeNumber),
    Queued(QueueEntry),
}

/// A sleep timer that runs.
#[derive(Clone, Copy)]
pub(super) enum Sleep {
    Episode,
    Until(Instant),
}

pub(super) struct Offer {
    pub(super) next: Next,
    pub(super) due: Instant,
}

/// A player that has taken the file.
pub(super) struct Started {
    pub(super) port: Arc<dyn PlayerPort>,
    pub(super) events: PortEvents,
    /// The first one that should have.
    pub(super) failed: Option<Backend>,
}

pub(super) struct Session {
    pub(super) id: u64,
    pub(super) show: WantedShow,
    pub(super) anilist_id: Option<AnilistId>,
    pub(super) title: String,
    pub(super) mode: Mode,
    pub(super) quality: QualityPref,
    /// The one in use, or the one to try first.
    pub(super) backend: Backend,
    pub(super) port: Option<Arc<dyn PlayerPort>>,
    pub(super) events: Option<PortEvents>,
    /// The events are still those of an episode that was left. Only what they say about the
    /// player itself counts, until another file is loaded.
    pub(super) events_are_old: bool,
    pub(super) control_lost: bool,
    /// Where the page last wanted the video. It says so once, maybe before there is a player.
    pub(super) video_rect: Option<Option<VideoRect>>,
    pub(super) mini_player: Option<bool>,
    /// The player of this file was started and cannot be controlled: nothing is heard of it
    /// until it ends.
    pub(super) launched: bool,
    pub(super) volume: u8,
    pub(super) muted: bool,
    pub(super) speed: f64,
    /// The volume and speed it began with. Only what was changed since is written back: the
    /// settings may have been changed meanwhile.
    pub(super) began_with: (u8, f64),
    pub(super) subtitles_visible: bool,
    pub(super) subtitle_scale: f64,
    pub(super) audio_delay: f64,
    pub(super) subtitle_delay: f64,
    pub(super) loop_file: bool,
    pub(super) deinterlace: bool,
    pub(super) hwdec_active: bool,
    pub(super) aspect_ratio: String,
    pub(super) video_zoom: f64,
    pub(super) video_rotate: i64,
    /// The episodes to play one after the other, the one on screen among them. Empty without
    /// a range.
    pub(super) range: Vec<EpisodeNumber>,
    /// The episodes known on disk for this show.
    pub(super) list: Option<Vec<EpisodeNumber>>,
    /// What waits, in order. The IDs count up from `last_entry`.
    pub(super) queue: Vec<QueueEntry>,
    pub(super) last_entry: u32,
    pub(super) sleep: Option<Sleep>,
    pub(super) ending: Option<Ending>,
    /// How the show is played. None until its first file is resolved.
    pub(super) playback: Option<ShowPlayback>,
    pub(super) poster: Poster,
    pub(super) phase: Phase,
    pub(super) file: File,
    /// Stored progress has changed since the page was last told.
    pub(super) library_changed: bool,
    /// The show came to its end since then.
    pub(super) show_finished: bool,
    pub(super) told_at: Instant,
}

/// What belongs to the episode, and is new for the next one.
pub(super) struct File {
    pub(super) episode: EpisodeNumber,
    /// Optional exact `local_files.id` (for variants, extras, or unmatched files).
    pub(super) file_id: Option<i64>,
    /// Until the file is resolved. From then on `position` counts.
    pub(super) start: Option<StartAt>,
    /// Where it was asked to start, until a player says how long it is.
    pub(super) unproven_start: Option<f64>,
    /// The local file on disk.
    pub(super) local: Option<LocalFile>,
    pub(super) position: f64,
    pub(super) duration: Option<f64>,
    pub(super) buffered_until: Option<f64>,
    pub(super) paused: bool,
    pub(super) buffering: bool,
    /// Since the first picture. Nothing is recorded before it.
    pub(super) sitting: Option<Clock>,
    /// It counts as watched.
    pub(super) watched: bool,
    /// The store knows.
    pub(super) watched_stored: bool,
    /// The user had the mark cleared after it counted.
    pub(super) forgotten: bool,
    pub(super) save_at: Instant,
    pub(super) skips: Skips,
    pub(super) tracks: Vec<TrackInfo>,
    /// The tracks chosen for the show that this file has not shown yet.
    pub(super) wanted_audio: Option<TrackChoice>,
    pub(super) wanted_subtitles: Option<TrackChoice>,
    pub(super) chapters: Vec<ChapterInfo>,
    pub(super) stats: Option<MediaStats>,
}

/// The show's picture, for the system's media panel.
pub(super) enum Poster {
    NotAsked,
    Asking(Work<Option<PathBuf>>),
    Known(Option<PathBuf>),
}

/// What can be skipped in the file, and what was done about it.
#[derive(Default)]
pub(super) struct Skips {
    /// As they were answered, whatever cut they are of.
    pub(super) known: Vec<StoredSegment>,
    pub(super) asking: Option<Work<Vec<StoredSegment>>>,
    pub(super) asked: Asked,
    /// Those that fit the file.
    pub(super) fitting: Vec<SkipSegment>,
    /// Those that the player marks.
    pub(super) marked: Vec<SkipSegment>,
    pub(super) offer: Option<SkipSegment>,
    /// Not skipped by themselves any more: that was done once, or the user went there.
    pub(super) spent: Vec<SegmentKind>,
    /// What is being skipped, until the jump has ended.
    pub(super) skipping: Option<SkipSegment>,
    /// A jump is under way, so what the position says is not playing.
    pub(super) jumping: bool,
    /// Where the user's last jump ended. The times may come after it.
    pub(super) went: Option<f64>,
}

#[derive(Default, Clone, Copy)]
pub(super) enum Asked {
    #[default]
    Not,
    WithoutLength,
    WithLength,
}

impl Skips {
    /// The player has been given another file, or this one once more.
    pub(super) fn reload(&mut self) {
        self.marked.clear();
        self.skipping = None;
        self.jumping = false;
    }

    pub(super) fn spend(&mut self, kind: SegmentKind) {
        if !self.spent.contains(&kind) {
            self.spent.push(kind);
        }
    }

    /// A jump has ended at `position`.
    pub(super) fn landed(&mut self, position: f64) {
        self.jumping = false;
        let skipped = self.skipping.take();
        if skipped.is_some_and(|skipped| (position - skipped.end).abs() < NEAR) {
            return;
        }
        self.went = Some(position);
    }

    /// Where the user went, nothing is skipped by itself: what they chose to see stays on screen.
    pub(super) fn spend_where_the_user_went(&mut self) {
        let Some(went) = self.went else { return };
        let there = self.fitting.iter();
        let there: Vec<_> = there
            .filter(|segment| (segment.start..segment.end).contains(&went))
            .map(|segment| segment.kind)
            .collect();
        for kind in there {
            self.spend(kind);
        }
    }
}

/// The time an episode really runs.
pub(super) struct Clock {
    pub(super) started_at: i64,
    pub(super) ran: Duration,
    pub(super) running_since: Option<Instant>,
}

impl File {
    pub(super) fn new(episode: EpisodeNumber, start: StartAt, file_id: Option<i64>) -> Self {
        let now = Instant::now();
        Self {
            episode,
            file_id,
            start: Some(start),
            unproven_start: None,
            local: None,
            position: 0.0,
            duration: None,
            buffered_until: None,
            paused: false,
            buffering: false,
            sitting: None,
            watched: false,
            watched_stored: false,
            forgotten: false,
            save_at: now + SAVE_EVERY,
            skips: Skips::default(),
            tracks: Vec::new(),
            wanted_audio: None,
            wanted_subtitles: None,
            chapters: Vec::new(),
            stats: None,
        }
    }

    pub(super) fn is_extra(&self) -> bool {
        self.local.as_ref().is_some_and(|local| local.is_extra)
    }

    pub(super) fn move_to(&mut self, position: f64) {
        self.position = position;
    }
}

impl Session {
    pub(super) fn new(id: u64, request: PlaybackRequest, settings: &Settings) -> Self {
        Self {
            id,
            show: request.show,
            anilist_id: match request.show {
                WantedShow::Anilist(id) => Some(id),
                WantedShow::Local(_) => None,
            },
            title: request.title,
            mode: request.mode,
            quality: request.quality,
            backend: request.backend.unwrap_or(settings.default_backend),
            port: None,
            events: None,
            events_are_old: false,
            control_lost: false,
            video_rect: None,
            mini_player: None,
            launched: false,
            volume: settings.volume,
            muted: false,
            speed: settings.speed,
            began_with: (settings.volume, settings.speed),
            subtitles_visible: settings.subtitles,
            subtitle_scale: settings.subtitle_scale,
            audio_delay: 0.0,
            subtitle_delay: 0.0,
            loop_file: false,
            deinterlace: false,
            hwdec_active: matches!(
                settings.hardware_decoding,
                moonreel_storage::settings::HardwareDecoding::Auto
            ),
            aspect_ratio: "-1".to_string(),
            video_zoom: 0.0,
            video_rotate: 0,
            range: Some(request.queue)
                .filter(|queue| queue.contains(&request.episode))
                .unwrap_or_default(),
            list: None,
            queue: Vec::new(),
            last_entry: 0,
            sleep: None,
            ending: None,
            playback: None,
            poster: Poster::NotAsked,
            // Replaced at once by the first resolve.
            phase: Phase::Ended(None),
            file: File::new(request.episode, request.start, request.file_id),
            library_changed: false,
            show_finished: false,
            told_at: Instant::now(),
        }
    }

    pub(super) fn state(&self) -> PlayerState {
        match self.phase {
            Phase::Resolving(_) => PlayerState::Resolving,
            Phase::Loading(_) => PlayerState::Loading,
            Phase::Playing if self.file.paused => PlayerState::Paused,
            Phase::Playing if self.file.buffering => PlayerState::Buffering,
            Phase::Playing => PlayerState::Playing,
            Phase::Ended(_) | Phase::Asking(_) => PlayerState::Ended,
        }
    }

    /// The show that what is watched is stored for. None for one that AniList does not know,
    /// and for an extra, which would be taken for an episode.
    pub(super) fn stored_for(&self) -> Option<AnilistId> {
        self.anilist_id.filter(|_| !self.file.is_extra())
    }

    pub(super) fn is_playing(&self) -> bool {
        matches!(self.phase, Phase::Playing)
    }

    pub(super) fn neighbour(
        &self,
        which: for<'a> fn(&'a [EpisodeNumber], &EpisodeNumber) -> Option<&'a EpisodeNumber>,
    ) -> Option<EpisodeNumber> {
        which(self.list.as_deref()?, &self.file.episode).cloned()
    }

    /// What comes after the episode that plays, if anything does by itself.
    pub(super) fn follower(&self, settings: &Settings) -> Option<Next> {
        if let Some(entry) = self.queue.first() {
            return Some(Next::Queued(entry.clone()));
        }
        let next = if self.range.is_empty() {
            self.neighbour(rules::next).filter(|_| settings.auto_next)
        } else {
            rules::next(&self.range, &self.file.episode).cloned()
        };
        next.map(Next::Episode)
    }

    /// The rest of a range becomes the head of the queue: from here on there is one order.
    pub(super) fn queue_the_range(&mut self) {
        let range = std::mem::take(&mut self.range);
        let rest = range
            .iter()
            .skip_while(|episode| **episode != self.file.episode)
            .skip(1)
            .map(|episode| QueueItem {
                show: self.show,
                title: self.title.clone(),
                episode: episode.clone(),
                mode: self.mode,
                file_id: None,
            })
            .collect();
        self.put_in_queue(0, rest);
    }

    /// Whether all of them had room.
    pub(super) fn put_in_queue(&mut self, at: usize, items: Vec<QueueItem>) -> bool {
        let wanted = items.len();
        let room = MOST_QUEUED.saturating_sub(self.queue.len());
        let mut last = self.last_entry;
        let entries: Vec<_> = items
            .into_iter()
            .take(room)
            .map(|item| {
                last = last.wrapping_add(1);
                QueueEntry { id: last, item }
            })
            .collect();
        self.last_entry = last;
        self.queue.splice(at..at, entries);
        wanted <= room
    }

    /// The session is about the show of `item` from here on. Gives the speed the other one
    /// began with and the one it was left at.
    pub(super) fn turn_to(&mut self, item: QueueItem) -> Option<(f64, f64)> {
        self.title = item.title;
        self.mode = item.mode;
        if self.show == item.show {
            return None;
        }
        self.show = item.show;
        self.anilist_id = item.show.anilist_id();
        self.list = None;
        self.poster = Poster::NotAsked;
        // What was chosen for the show that is left is not chosen for this one.
        self.playback = None;
        Some((self.began_with.1, self.speed))
    }

    /// The show's own speed and subtitle delay, where the user has set them.
    pub(super) fn play_as_kept(&mut self, playback: ShowPlayback, settings: &Settings) {
        self.speed = playback.speed.unwrap_or(settings.speed);
        self.began_with.1 = self.speed;
        self.subtitle_delay = playback.subtitle_delay.unwrap_or_default();
        self.playback = Some(playback);
    }

    pub(super) fn capabilities(&self) -> Capabilities {
        match &self.port {
            Some(port) if !self.control_lost && !self.launched => port.capabilities(),
            _ => Capabilities::default(),
        }
    }

    pub(super) fn snapshot(&self) -> PlayerSnapshot {
        let file = &self.file;
        let local = file.local.as_ref();
        let offer = match &self.phase {
            Phase::Ended(offer) => offer.as_ref(),
            _ => None,
        };
        PlayerSnapshot {
            session_id: self.id,
            backend: self.backend,
            capabilities: self.capabilities(),
            state: self.state(),
            anilist_id: self.anilist_id,
            title: self.title.clone(),
            episode: file.episode.clone(),
            mode: self.mode,
            is_local_file: local.is_some(),
            position: file.position,
            duration: file.duration,
            buffered_until: None,
            paused: file.paused,
            volume: self.volume,
            muted: self.muted,
            speed: self.speed,
            subtitles_available: local.is_some_and(|file| file.has_subtitles),
            subtitles_visible: self.subtitles_visible,
            quality: local.map(|file| file.quality.clone()).unwrap_or_default(),
            qualities: Vec::new(),
            quality_fallback: false,
            quality_wanted: self.quality,
            start: file.start.unwrap_or(StartAt::Seconds(file.position)),
            next_offer: offer.map(|offer| next_offer(&offer.next, seconds_left(offer.due))),
            offer_due: offer.map(|offer| offer.due),
            asks_if_watched: matches!(self.phase, Phase::Asking(_)),
            segments: file.skips.fitting.clone(),
            skip_offer: file.skips.offer.filter(|_| self.is_playing()),
            has_next: !self.queue.is_empty() || self.neighbour(rules::next).is_some(),
            has_previous: self.neighbour(rules::previous).is_some(),
            range: self
                .range
                .first()
                .zip(self.range.last())
                .map(|(first, last)| EpisodeRange {
                    first: first.clone(),
                    last: last.clone(),
                }),
            queue: self.queue.clone(),
            sleep: self.sleep.map(|sleep| match sleep {
                Sleep::Episode => SleepTimer::Episode,
                Sleep::Until(due) => SleepTimer::Minutes(minutes_left(due)),
            }),
            ending: None,
            error: self.control_lost.then(|| PlayerError::IpcLost.into()),
            tracks: file.tracks.clone(),
            chapters: file.chapters.clone(),
            audio_delay: self.audio_delay,
            subtitle_delay: self.subtitle_delay,
            subtitle_scale: self.subtitle_scale,
            loop_file: self.loop_file,
            deinterlace: self.deinterlace,
            hwdec_active: self.hwdec_active,
            aspect_ratio: self.aspect_ratio.clone(),
            video_zoom: self.video_zoom,
            video_rotate: self.video_rotate,
            stats: file.stats.clone(),
        }
    }

    /// Counts the time that passed in the state before this.
    pub(super) fn run_clock(&mut self) {
        let runs = self.state() == PlayerState::Playing;
        let Some(clock) = &mut self.file.sitting else {
            return;
        };
        let now = Instant::now();
        if let Some(since) = clock.running_since.take() {
            clock.ran += now - since;
        }
        clock.running_since = runs.then_some(now);
    }

    /// None while there is nothing to play.
    pub(super) fn media(&self) -> Option<Media> {
        let title = format!("{} Episode {}", self.title, self.file.episode.0);
        let file = self.file.local.as_ref()?;
        let media = Media::of(title, file);
        Some(Media {
            show: self.title.clone(),
            episode: self.file.episode.0.clone(),
            start: self.file.position,
            paused: self.file.paused,
            volume: self.volume,
            muted: self.muted,
            speed: self.speed,
            subtitles_visible: self.subtitles_visible,
            subtitle_scale: self.subtitle_scale,
            subtitle_delay: self.subtitle_delay,
            audio_delay: self.audio_delay,
            ..media
        })
    }
}

pub(super) fn next_offer(next: &Next, seconds: u8) -> NextOffer {
    let (episode, queued) = match next {
        Next::Episode(episode) => (episode.clone(), None),
        Next::Queued(entry) => (entry.item.episode.clone(), Some(entry.item.clone())),
    };
    NextOffer {
        episode,
        seconds,
        queued,
    }
}

/// What the task waits for.
pub(super) enum Input {
    Closing,
    Message(Option<Message>),
    Resolved(Result<Source, CommandError>),
    Started(Result<Started, CommandError>),
    Segments(Vec<StoredSegment>),
    Poster(Option<PathBuf>),
    Event(PortEvent),
    SaveDue,
    SleepDue,
    NextDue,
    Unanswered,
}

impl Phase {
    pub(super) async fn step(&mut self) -> Input {
        match self {
            Self::Resolving(work) => Input::Resolved(result_of(work).await),
            Self::Loading(Some(work)) => {
                let result = result_of(work).await;
                // It must not be awaited a second time.
                *self = Self::Loading(None);
                Input::Started(result)
            }
            Self::Ended(Some(offer)) => {
                sleep_until(offer.due).await;
                Input::NextDue
            }
            Self::Asking(due) => {
                sleep_until(*due).await;
                Input::Unanswered
            }
            Self::Loading(None) | Self::Playing | Self::Ended(None) => std::future::pending().await,
        }
    }
}
