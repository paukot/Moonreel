// SPDX-License-Identifier: GPL-3.0-or-later

//! Session actor event loop (`Stage`) driving playback, skips, persistence, and media controls.

use super::*;

/// As the players name the kinds of tracks.
const AUDIO: &str = "audio";
const SUBTITLES: &str = "sub";

pub(super) struct Stage {
    pub(super) parts: PlayerParts,
    pub(super) inbox: mpsc::UnboundedReceiver<Message>,
    pub(super) closing: CancellationToken,
    /// The player left a command without an answer, and those behind it still wait in the inbox.
    pub(super) player_hangs: bool,
    pub(super) snapshots: watch::Sender<Option<PlayerSnapshot>>,
    pub(super) events: mpsc::UnboundedSender<PlayerEvent>,
    pub(super) session: Option<Session>,
}

impl Stage {
    pub(super) async fn run(mut self) {
        loop {
            match self.next_input().await {
                Input::Message(None) => {
                    self.finish(None).await;
                    return;
                }
                Input::Closing => {
                    self.finish(None).await;
                    for port in &self.parts.ports {
                        if timeout(PORT_ANSWERS, port.quit()).await.is_err() {
                            tracing::warn!("the player did not quit in time");
                        }
                    }
                    return;
                }
                Input::Message(Some(Message::Play(id, request))) => self.play(id, request).await,
                Input::Message(Some(Message::Command(command))) => self.command(command).await,
                Input::Message(Some(Message::Key(key))) => self.on_key(key).await,
                Input::Message(Some(Message::MarksCleared(show))) => self.on_marks_cleared(show),
                Input::Message(Some(Message::PlaybackForgotten(show))) => {
                    self.on_playback_forgotten(show);
                }
                Input::Message(Some(Message::Moved {
                    from,
                    to,
                    title,
                    done,
                })) => {
                    self.on_moved(from, to, title).await;
                    // Whoever asked may have given up.
                    let _ = done.send(());
                }
                Input::Resolved(Ok(source)) => self.on_resolved(source).await,
                Input::Started(Ok(started)) => self.on_started(started).await,
                Input::Resolved(Err(error)) | Input::Started(Err(error)) => {
                    if error.code == PlayerError::FileMissing.code()
                        && let Some(session) = &mut self.session
                    {
                        // The file is marked now.
                        session.library_changed = true;
                    }
                    self.finish(Some(error)).await;
                }
                Input::Segments(answer) => self.on_segments(answer).await,
                Input::Poster(file) => self.on_poster(file),
                Input::Event(event) => self.on_event(event).await,
                Input::SaveDue => {
                    self.save().await;
                }
                Input::SleepDue => self.fall_asleep().await,
                Input::NextDue => self.play_offer().await,
                Input::Unanswered => self.finish(None).await,
            }
        }
    }

    async fn next_input(&mut self) -> Input {
        if self.inbox.is_empty() {
            self.player_hangs = false;
        }
        let Some(session) = &mut self.session else {
            return tokio::select! {
                biased;
                () = self.closing.cancelled() => Input::Closing,
                message = self.inbox.recv() => Input::Message(message),
            };
        };
        let saves = session.state() == PlayerState::Playing;
        let save_at = session.file.save_at;
        let sleep_at = match session.sleep {
            Some(Sleep::Until(due)) => Some(due),
            Some(Sleep::Episode) | None => None,
        };
        let Session {
            phase,
            events,
            poster,
            file,
            ..
        } = session;
        let segments = &mut file.skips.asking;
        tokio::select! {
            biased;
            () = self.closing.cancelled() => Input::Closing,
            // The user comes first.
            message = self.inbox.recv() => Input::Message(message),
            input = phase.step() => input,
            event = async { events.as_mut()?.recv().await }, if events.is_some() => {
                Input::Event(event.unwrap_or(PortEvent::Closed))
            }
            () = async { sleep_until(sleep_at.unwrap_or(save_at)).await }, if sleep_at.is_some() => {
                Input::SleepDue
            }
            () = sleep_until(save_at), if saves => Input::SaveDue,
            // Behind the player: what they bring can wait, and so it never holds up playing.
            // A task that failed answers too, with nothing: it must not be asked a second time.
            Some(answer) = async { Some(segments.as_mut()?.await.unwrap_or_default()) },
                if segments.is_some() => Input::Segments(answer),
            Some(file) = async {
                match poster {
                    Poster::Asking(work) => Some(work.await.unwrap_or_default()),
                    Poster::NotAsked | Poster::Known(_) => None,
                }
            } => Input::Poster(file),
        }
    }

    // Telling

    /// After every change of the session.
    fn publish(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.run_clock();
        session.told_at = Instant::now();
        let snapshot = Some(session.snapshot());
        let library_changed = std::mem::take(&mut session.library_changed);
        let finished = std::mem::take(&mut session.show_finished);
        if let Some(anilist_id) = session.anilist_id.filter(|_| library_changed) {
            self.tell(PlayerEvent::LibraryChanged {
                anilist_id,
                finished,
            });
        }
        self.set_snapshot(snapshot);
    }

    fn set_snapshot(&self, snapshot: Option<PlayerSnapshot>) {
        let cover = match self.session.as_ref().map(|session| &session.poster) {
            Some(Poster::Known(file)) => file.as_deref(),
            _ => None,
        };
        let shown = snapshot.as_ref();
        let media = &self.parts.media;
        media.show(shown.and_then(|snapshot| now_playing(snapshot, cover)));
        self.snapshots.send_if_modified(|current| {
            let changed = *current != snapshot;
            *current = snapshot;
            changed
        });
    }

    fn tell(&self, event: PlayerEvent) {
        // Nobody listens any more when the app ends.
        drop(self.events.send(event));
    }

    fn warn(&self, code: &str, error: Option<CommandError>) {
        self.tell(PlayerEvent::Toast(Toast {
            code: code.into(),
            params: error.map(|error| error.params).unwrap_or_default(),
            level: ToastLevel::Warning,
        }));
    }

    // Steps

    async fn play(&mut self, id: u64, request: PlaybackRequest) {
        // What waits, when to stop and where the video goes was not about the episode that is
        // left.
        let kept = self.session.as_mut().map(|session| {
            let queue = std::mem::take(&mut session.queue);
            let waiting = (queue, session.last_entry, session.sleep.take());
            (waiting, (session.video_rect, session.mini_player))
        });
        self.finish(None).await;
        let settings = self.parts.store.settings();
        tracing::info!(session = id, "a playback session starts");
        tracing::debug!(
            show = %request
                .show
                .anilist_id()
                .map_or_else(|| format!("{:?}", request.show), mark_show),
            episode = %request.episode.0,
            "to play"
        );
        let mut session = Session::new(id, request, &settings);
        if let Some((waiting, place)) = kept {
            (session.queue, session.last_entry, session.sleep) = waiting;
            (session.video_rect, session.mini_player) = place;
        }
        self.session = Some(session);
        self.resolve();
    }

    async fn on_moved(&mut self, from: WantedShow, to: AnilistId, title: Option<String>) {
        if let Some(session) = &mut self.session {
            let waiting = session.queue.iter_mut().map(|entry| &mut entry.item);
            for item in waiting.filter(|item| item.show == from) {
                item.show = WantedShow::Anilist(to);
                if let Some(title) = &title {
                    item.title.clone_from(title);
                }
            }
        }
        if let Some(session) = &mut self.session
            && session.show == from
        {
            session.show = WantedShow::Anilist(to);
            session.anilist_id = Some(to);
            if let Some(title) = title {
                session.title = title;
            }
            // What was asked about the show it was taken for is of no use.
            session.poster = Poster::NotAsked;
            let skips = &mut session.file.skips;
            (skips.known, skips.asking, skips.asked) = (Vec::new(), None, Asked::Not);
            if matches!(session.phase, Phase::Resolving(_)) {
                return self.resolve();
            }
            // What was chosen before the show was known is the later word.
            if let Some(chosen) = session.playback.take() {
                let kept = self.parts.store.show_playback(to).await;
                session.playback = Some(ShowPlayback {
                    audio: chosen.audio.or(kept.audio),
                    subtitles: chosen.subtitles.or(kept.subtitles),
                    subtitle_delay: chosen.subtitle_delay.or(kept.subtitle_delay),
                    speed: chosen.speed.or(kept.speed),
                });
            }
            self.ask_about_show();
            self.follow_segments().await;
            self.publish();
        }
    }

    fn on_marks_cleared(&mut self, show: Option<AnilistId>) {
        if let Some(session) = &mut self.session
            && (show.is_none() || session.anilist_id == show)
        {
            // The next save stores it again, if the episode on screen still counts as watched.
            session.file.forgotten |= session.file.watched;
            session.file.watched_stored = false;
        }
    }

    fn on_playback_forgotten(&mut self, show: AnilistId) {
        if let Some(session) = &mut self.session
            && session.anilist_id == Some(show)
            && session.playback.is_some()
        {
            session.playback = Some(ShowPlayback::default());
        }
    }

    /// Nothing plays until the local file of the episode is found.
    fn resolve(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.phase = Phase::Resolving(source_of(&self.parts, session));
        self.ask_about_show();
        self.publish();
    }

    /// Asks what is not known yet about the show and the episode. Nothing waits for it.
    fn ask_about_show(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        let Some(id) = session.anilist_id else { return };
        if matches!(session.poster, Poster::NotAsked) {
            let extras = self.parts.extras.clone();
            session.poster = Poster::Asking(work(async move { extras.poster(id).await }));
        }
        if session.file.is_extra() {
            return;
        }
        let duration = session.file.duration;
        let skips = &mut session.file.skips;
        if skips.asking.is_some() {
            return;
        }
        // Once without the file's length, and once with it, which may fit a cut better.
        skips.asked = match (skips.asked, duration) {
            (Asked::Not, None) => Asked::WithoutLength,
            (Asked::Not | Asked::WithoutLength, Some(_)) => Asked::WithLength,
            _ => return,
        };
        let extras = self.parts.extras.clone();
        let episode = session.file.episode.clone();
        skips.asking = Some(work(async move {
            extras.skip_times(id, &episode, duration).await
        }));
    }

    async fn on_segments(&mut self, answer: Vec<StoredSegment>) {
        let Some(session) = &mut self.session else {
            return;
        };
        let skips = &mut session.file.skips;
        skips.asking = None;
        // An empty second answer says nothing against the first.
        if !answer.is_empty() {
            skips.known = answer;
        }
        self.ask_about_show();
        self.follow_segments().await;
        self.check_watched().await;
        self.publish();
    }

    fn on_poster(&mut self, file: Option<PathBuf>) {
        if let Some(session) = &mut self.session {
            session.poster = Poster::Known(file);
            self.publish();
        }
    }

    fn take_file(&mut self, file: LocalFile, list: Vec<EpisodeNumber>) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.library_changed |= file.is_back;
        session.list = Some(list);
        if file.is_extra {
            // No episode comes before or after it, and the times asked for are those of one.
            session.list = None;
            session.file.skips = Skips::default();
        }
        session.file.local = Some(file);
    }

    async fn on_resolved(&mut self, source: Source) {
        self.take_file(source.file, source.list);
        // The ID of a show may only be known now.
        self.ask_about_show();
        let store = &self.parts.store;
        let Some(session) = &mut self.session else {
            return;
        };
        if let Some(playback) = source.playback {
            session.play_as_kept(playback, &store.settings());
        }
        if let Some(playback) = &session.playback {
            session.file.wanted_audio.clone_from(&playback.audio);
            session
                .file
                .wanted_subtitles
                .clone_from(&playback.subtitles);
        }
        let stored_for = session.stored_for();
        let file = &mut session.file;
        let is_first = file.start.is_some();
        match file.start.take() {
            Some(StartAt::Resume) => {
                if let Some(id) = stored_for
                    && let Some(saved) = store.progress(id, &file.episode).await
                {
                    let threshold = store.settings().watched_threshold;
                    file.position = rules::resume_at(saved.seconds, saved.duration, threshold)
                        .unwrap_or_default();
                }
            }
            Some(StartAt::Seconds(seconds)) => file.position = seconds.max(0.0),
            Some(StartAt::Beginning) | None => {}
        }
        if is_first {
            let length = file.local.as_ref().and_then(|local| local.length);
            file.position = rules::start_within(file.position, length);
            file.unproven_start = Some(file.position);
        }
        self.load().await;
    }

    /// Hands the file to a player, at the position of the session.
    async fn load(&mut self) {
        self.drop_offer().await;
        let Some(session) = &mut self.session else {
            return;
        };
        let Some(media) = session.media() else {
            return self.finish(Some(PlayerError::FileMissing.into())).await;
        };
        let last = std::mem::replace(&mut session.phase, Phase::Loading(None));
        self.abandon(last).await;
        let Some(session) = &mut self.session else {
            return;
        };
        // What still comes from the last file is of no interest.
        session.events = None;
        session.events_are_old = false;
        session.launched = false;
        session.file.buffering = false;
        session.file.buffered_until = None;
        session.file.skips.reload();
        let ports: Vec<_> = rules::backends_to_try(session.backend)
            .map(|backend| {
                let mut ports = self.parts.ports.iter();
                (backend, ports.find(|port| port.backend() == backend))
            })
            // Of those that are not in this build, only the wanted one is worth a word.
            .filter(|(backend, port)| port.is_some() || *backend == session.backend)
            .map(|(backend, port)| (backend, port.cloned()))
            .collect();
        let wants_flatpak = self.parts.store.settings().mpv_flatpak;
        let start = start_first(ports, media, wants_flatpak);
        session.phase = Phase::Loading(Some(work(start)));
        self.publish();
    }

    /// A player that was about to start may be there by now, with the wrong file. True when that
    /// was so.
    async fn abandon(&self, phase: Phase) -> bool {
        let Phase::Loading(Some(work)) = phase else {
            return false;
        };
        end(work).await;
        // Any of them may have been the one.
        stop(&self.parts.ports).await;
        true
    }

    async fn on_started(&mut self, started: Started) {
        let Some(session) = &mut self.session else {
            return;
        };
        let used = started.port.backend();
        tracing::info!(
            session = session.id,
            backend = backend_name(used),
            "the player has the file"
        );
        session.backend = used;
        session.port = Some(started.port);
        session.events = Some(started.events);
        session.control_lost = false;
        session.phase = Phase::Loading(None);
        let (rect, mini) = (session.video_rect, session.mini_player);
        if let Some(rect) = rect {
            self.ask_port(PortCommand::SetVideoRect(rect)).await;
        }
        if let Some(mini) = mini {
            self.ask_port(PortCommand::SetMiniPlayer(mini)).await;
        }
        if let Some(backend) = started.failed {
            let error = PlayerError::BackendStartFailed {
                backend,
                detail: String::new(),
            };
            let error = CommandError::from(error).with_param("used", backend_name(used));
            self.warn(&error.code.clone(), Some(error));
        }
        self.publish();
    }

    // What the player tells

    async fn on_event(&mut self, event: PortEvent) {
        let Some(session) = &mut self.session else {
            return;
        };
        let is_of_the_player = matches!(
            event,
            PortEvent::Closed
                | PortEvent::ControlLost
                | PortEvent::Volume(_)
                | PortEvent::Muted(_)
                | PortEvent::Speed(_)
                | PortEvent::SubtitlesVisible(_)
                | PortEvent::AudioDelay(_)
                | PortEvent::SubtitleDelay(_)
                | PortEvent::SubtitleScale(_)
                | PortEvent::LoopFile(_)
                | PortEvent::Deinterlace(_)
                | PortEvent::AspectRatio(_)
                | PortEvent::VideoZoom(_)
                | PortEvent::VideoRotate(_)
                | PortEvent::HwdecActive(_)
                | PortEvent::ScreenshotSaved(_)
        );
        if session.events_are_old && !is_of_the_player {
            return;
        }
        let is_playing = session.is_playing();
        let is_loaded = is_playing || matches!(session.phase, Phase::Loading(None));
        let file = &mut session.file;
        match event {
            PortEvent::Loaded if is_loaded => return self.on_loaded().await,
            PortEvent::EndOfFile if is_playing => {
                return if rules::is_the_end(file.position, file.duration) {
                    self.on_end_of_file().await
                } else {
                    self.on_failure("over before its end".into()).await
                };
            }
            PortEvent::EndOfFile if is_loaded => {
                return self.on_failure("over before it began".into()).await;
            }
            PortEvent::Failed(detail) if is_loaded => return self.on_failure(detail).await,
            PortEvent::NextPressed => return self.command(PlayerCommand::Next).await,
            PortEvent::SkipPressed => return self.command(PlayerCommand::SkipSegment).await,
            PortEvent::CancelNextPressed => {
                return self.command(PlayerCommand::CancelAutoNext).await;
            }
            PortEvent::Closed if session.launched && is_playing => {
                return self.on_launched_over().await;
            }
            PortEvent::Closed => return self.finish(None).await,
            PortEvent::LaunchOnly => {
                session.launched = true;
                // It cannot pause, whatever the player before it did.
                file.paused = false;
                // A range needs a player that says when a file has ended: this episode plays,
                // and the range ends with it.
                let goes_on = rules::next(&session.range, &file.episode).is_some();
                session.range.clear();
                if goes_on {
                    let backend = backend_name(session.backend).into();
                    self.tell(PlayerEvent::Toast(Toast {
                        code: "player.range_ended".into(),
                        params: [("backend".into(), ErrorParam::Text(backend))].into(),
                        level: ToastLevel::Warning,
                    }));
                }
            }

            PortEvent::Position(at) if is_playing => {
                file.move_to(at);
                let offers_change = self.follow_segments().await;
                self.check_watched().await;
                return if offers_change {
                    self.publish()
                } else {
                    self.publish_moving()
                };
            }
            PortEvent::BufferedUntil(at) => {
                file.buffered_until = Some(at);
                return self.publish_moving();
            }
            PortEvent::Seeking if is_playing => {
                file.skips.jumping = true;
                return;
            }
            PortEvent::Seeked(at) if is_playing => {
                file.position = at;
                file.skips.landed(at);
                self.follow_segments().await;
                self.check_watched().await;
                self.save_visibly().await;
            }
            PortEvent::Paused(paused) => {
                let stops = paused && !file.paused;
                file.paused = paused;
                if stops && is_playing {
                    self.save_visibly().await;
                }
                self.follow_segments().await;
            }
            PortEvent::Duration(duration) => {
                file.duration = Some(duration);
                // Players show the end then, or nothing, and report that the episode is over. Asked
                // once: a stream that is replaced goes on where the user has been.
                if let Some(start) = file.unproven_start.take()
                    && rules::start_within(start, file.duration) < start
                {
                    file.position = 0.0;
                    return self.load().await;
                }
                self.ask_about_show();
                self.follow_segments().await;
            }
            PortEvent::Buffering(buffering) => file.buffering = buffering,
            PortEvent::Volume(volume) => session.volume = volume,
            PortEvent::Muted(muted) => session.muted = muted,
            PortEvent::Speed(speed) => {
                let changes = speed != session.speed;
                session.speed = speed;
                // Before a file plays, the player tells what it started with.
                if is_playing && changes {
                    self.keep(|playback| playback.speed = Some(speed)).await;
                }
            }
            PortEvent::SubtitlesVisible(visible) => session.subtitles_visible = visible,
            PortEvent::TracksChanged(tracks) => {
                file.tracks = tracks;
                self.choose_tracks().await;
            }
            PortEvent::ChaptersChanged(chapters) => {
                file.chapters = chapters;
                self.follow_segments().await;
            }
            PortEvent::StatsUpdated(stats) => file.stats = Some(stats),
            PortEvent::AudioDelay(delay) => session.audio_delay = delay,
            PortEvent::SubtitleDelay(delay) => session.subtitle_delay = delay,
            PortEvent::SubtitleScale(scale) => session.subtitle_scale = scale,
            PortEvent::LoopFile(on) => session.loop_file = on,
            PortEvent::Deinterlace(on) => session.deinterlace = on,
            PortEvent::AspectRatio(ratio) => session.aspect_ratio = ratio,
            PortEvent::VideoZoom(zoom) => session.video_zoom = zoom,
            PortEvent::VideoRotate(deg) => session.video_rotate = deg,
            PortEvent::HwdecActive(active) => session.hwdec_active = active,
            PortEvent::ScreenshotSaved(file_name) => {
                self.tell(PlayerEvent::Toast(Toast {
                    code: "player.screenshot_saved".into(),
                    params: [("file".into(), ErrorParam::Text(file_name))].into(),
                    level: ToastLevel::Info,
                }));
                return;
            }
            PortEvent::ControlLost => {
                tracing::warn!(
                    session = session.id,
                    "the player cannot be reached any more"
                );
                session.control_lost = true;
                self.follow_segments().await;
            }
            // Of a file that is over.
            PortEvent::Loaded
            | PortEvent::Position(_)
            | PortEvent::Seeking
            | PortEvent::Seeked(_)
            | PortEvent::EndOfFile
            | PortEvent::Failed(_) => return,
        }
        self.publish();
    }

    /// For what changes all the time.
    fn publish_moving(&mut self) {
        let due =
            |session: &Session| session.told_at.elapsed() >= TELL_EVERY || session.library_changed;
        if self.session.as_ref().is_some_and(due) {
            self.publish();
        }
    }

    /// The position, the times or the playing have changed: what is on offer and marked
    /// follows, and what the settings skip by themselves is skipped. True when the offer has
    /// changed, which the page hears at once.
    async fn follow_segments(&mut self) -> bool {
        let settings = self.parts.store.settings();
        let Some(session) = &mut self.session else {
            return false;
        };
        let plays = session.is_playing();
        let is_controlled = session.capabilities().control;
        let file = &mut session.file;
        let chapter_segments = segments::from_chapters(&file.chapters, file.duration);
        let skips = &mut file.skips;
        let online_segments = if settings.skip_times {
            segments::usable(&skips.known, file.duration)
        } else {
            Vec::new()
        };
        skips.fitting = segments::merge_with_chapters(chapter_segments, online_segments);
        skips.spend_where_the_user_went();
        let mark = (plays && skips.marked != skips.fitting).then(|| skips.fitting.clone());
        if let Some(segments) = &mark {
            skips.marked.clone_from(segments);
        }
        if let Some(segments) = mark {
            self.ask_port(PortCommand::Chapters(segments)).await;
        }

        let Some(session) = &mut self.session else {
            return false;
        };
        let file = &mut session.file;
        // Where a jump passes is not where playing has got.
        if file.skips.jumping {
            return false;
        }
        let here = segments::offered(&file.skips.fitting, file.position)
            .filter(|_| plays && is_controlled)
            .filter(|segment| file.skips.skipping != Some(*segment));
        // Looked for among all that hold the position: the one that is offered may be one that is
        // not to be skipped. A jump under way is not cut short by one to an earlier place.
        let skips = &file.skips;
        let by_itself = segments::holding(&skips.fitting, file.position)
            .filter(|_| plays && is_controlled && !file.paused)
            .filter(|segment| skips.skipping.is_none_or(|to| segment.end > to.end))
            .find(|segment| {
                !skips.spent.contains(&segment.kind)
                    && segments::is_skipped_by_itself(segment.kind, &settings)
            });
        if let Some(segment) = by_itself {
            self.skip(segment).await;
            return true;
        }
        let kind = |segment: Option<SkipSegment>| segment.map(|segment| segment.kind);
        let before = std::mem::replace(&mut file.skips.offer, here);
        if kind(before) == kind(here) {
            return false;
        }
        self.ask_port(PortCommand::SkipOffer(kind(here))).await;
        if let Some(segment) = here {
            self.tell(PlayerEvent::SkipOffer(segment));
        }
        true
    }

    /// Takes the offer back, and with it what the player says of it. Before the file that it
    /// was made in is left: nothing after that knows of it.
    async fn drop_offer(&mut self) {
        let session = self.session.as_mut();
        if session.is_some_and(|session| session.file.skips.offer.take().is_some()) {
            self.ask_port(PortCommand::SkipOffer(None)).await;
        }
    }

    /// To the end of `segment`, or of the episode where that is all that is left.
    async fn skip(&mut self, segment: SkipSegment) {
        let Some(session) = &mut self.session else {
            return;
        };
        let duration = session.file.duration;
        session.file.skips.spend(segment.kind);
        self.drop_offer().await;
        if segments::ends_the_file(segment, duration) {
            // The player drops the file, and the rule for its end does the rest.
            self.ask_port(PortCommand::Unload).await;
            return self.on_end_of_file().await;
        }
        if let Some(session) = &mut self.session {
            session.file.skips.skipping = Some(segment);
        }
        if !self.ask_port(PortCommand::SeekTo(segment.end)).await
            && let Some(session) = &mut self.session
        {
            session.file.skips.skipping = None;
        }
    }

    async fn on_loaded(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.phase = Phase::Playing;
        let file = &mut session.file;
        file.save_at = Instant::now() + SAVE_EVERY;
        file.sitting.get_or_insert_with(|| Clock {
            started_at: unix_now(),
            ran: Duration::ZERO,
            running_since: None,
        });
        self.choose_tracks().await;
        self.follow_segments().await;
        self.publish();
    }

    /// The tracks that were chosen for the show, once the file that plays has them.
    async fn choose_tracks(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        let is_playing = session.is_playing();
        let file = &mut session.file;
        if !is_playing || file.tracks.is_empty() {
            return;
        }
        let tracks = &file.tracks;
        let find = |wanted: &mut Option<TrackChoice>, kind| {
            let track = rules::chosen_track(wanted.as_ref()?, kind, tracks)?;
            *wanted = None;
            let is_on = |track: &&TrackInfo| track.kind == kind && track.selected;
            let current = tracks.iter().find(is_on).map(|track| track.id);
            (track != current).then_some(track)
        };
        let audio = find(&mut file.wanted_audio, AUDIO);
        let subtitles = find(&mut file.wanted_subtitles, SUBTITLES);
        if let Some(track) = audio {
            self.ask_port(PortCommand::SetAudioTrack(track)).await;
        }
        if let Some(track) = subtitles {
            self.ask_port(PortCommand::SetSubtitleTrack(track)).await;
        }
    }

    /// Keeps a choice of the user for the other episodes of the show.
    async fn keep(&mut self, choose: impl FnOnce(&mut ShowPlayback)) {
        let Some(session) = &mut self.session else {
            return;
        };
        let playback = session.playback.get_or_insert_default();
        choose(playback);
        // A show that AniList does not know is remembered for this session only.
        if let Some(id) = session.anilist_id {
            self.parts.store.keep_show_playback(id, playback).await;
        }
    }

    async fn keep_track(&mut self, kind: &str, id: Option<i64>) {
        let Some(session) = &mut self.session else {
            return;
        };
        let file = &mut session.file;
        let mut tracks = file.tracks.iter().filter(|track| track.kind == kind);
        let choice = match id {
            None => TrackChoice::Off,
            Some(id) => match tracks.find(|track| track.id == id) {
                Some(track) => TrackChoice::Track {
                    lang: track.lang.clone(),
                    title: track.title.clone(),
                },
                None => return,
            },
        };
        if kind == AUDIO {
            file.wanted_audio = None;
            self.keep(|playback| playback.audio = Some(choice)).await;
        } else {
            file.wanted_subtitles = None;
            self.keep(|playback| playback.subtitles = Some(choice))
                .await;
        }
    }

    async fn on_end_of_file(&mut self) {
        self.drop_offer().await;
        let Some(session) = &mut self.session else {
            return;
        };
        let file = &mut session.file;
        // The last position told is a little older.
        let end = file.duration.unwrap_or_default().max(file.position);
        (file.position, file.duration) = (end, Some(end));
        self.mark_watched().await;
        self.end_sitting().await;
        if let Some(session) = &mut self.session {
            session.phase = Phase::Ended(None);
            session.ending = Some(Ending::Finished);
        }
        self.publish();
        self.offer_next().await;
    }

    /// The file could not be loaded or broke off.
    async fn on_failure(&mut self, detail: String) {
        self.save_visibly().await;
        self.drop_offer().await;
        self.finish(Some(PlayerError::FileFailed { detail }.into()))
            .await;
    }

    // What comes next

    /// The episode is over: counts down to the next one, or ends the session. The queue comes
    /// first, also with auto-next off. In a range the next one is that of the range, and after
    /// its last nothing.
    async fn offer_next(&mut self) {
        let settings = self.parts.store.settings();
        let Some(session) = &mut self.session else {
            return;
        };
        let stays_awake = !matches!(session.sleep, Some(Sleep::Episode));
        let next = session.follower(&settings).filter(|_| stays_awake);
        let Some(next) = next else {
            return self.finish(None).await;
        };
        let seconds = settings.auto_next_seconds;
        if seconds == 0 {
            return self.follow_with(next).await;
        }
        let offer = next_offer(&next, seconds);
        session.phase = Phase::Ended(Some(Offer {
            next,
            due: Instant::now() + Duration::from_secs(seconds.into()),
        }));
        self.ask_port(PortCommand::Countdown(Some(offer.clone())))
            .await;
        self.tell(PlayerEvent::NextOffer(offer));
        self.publish();
    }

    async fn play_offer(&mut self) {
        if let Some(session) = &self.session
            && let Phase::Ended(Some(offer)) = &session.phase
        {
            let next = offer.next.clone();
            self.follow_with(next).await;
        }
    }

    /// Goes on by itself. An episode of the queue was picked by the user, and begins where it
    /// was left like any other that was.
    async fn follow_with(&mut self, next: Next) {
        match next {
            Next::Episode(episode) => self.change_episode(episode, StartAt::Beginning).await,
            Next::Queued(entry) => self.play_queued(entry.id).await,
        }
    }

    async fn play_queued(&mut self, id: u32) {
        let Some(session) = &mut self.session else {
            return;
        };
        let Some(at) = session.queue.iter().position(|entry| entry.id == id) else {
            return;
        };
        let item = session.queue.remove(at).item;
        let start = self.start_of_a_pick();
        self.change(item.episode.clone(), item.file_id, Some(item), start)
            .await;
    }

    /// The time of the sleep timer has run out.
    async fn fall_asleep(&mut self) {
        if let Some(session) = &mut self.session {
            session.ending = Some(Ending::Asleep);
        }
        self.finish(None).await;
    }

    /// Changes the queue. A countdown that runs begins again, for what is next now.
    async fn change_queue(&mut self, change: impl FnOnce(&mut Session) -> bool) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.queue_the_range();
        let had_room = change(session);
        let counts_down = matches!(session.phase, Phase::Ended(Some(_)));
        if !had_room {
            self.tell(PlayerEvent::Toast(Toast {
                code: "player.queue_full".into(),
                params: [("most".into(), ErrorParam::Number(MOST_QUEUED as f64))].into(),
                level: ToastLevel::Warning,
            }));
        }
        self.publish();
        if counts_down {
            self.offer_next().await;
        }
    }

    /// Goes on to an episode the user has picked. The page cannot be asked for a start here, and
    /// one from the beginning would overwrite the position that is kept.
    async fn go_to(&mut self, episode: EpisodeNumber) {
        let start = self.start_of_a_pick();
        self.change_episode(episode, start).await;
    }

    fn start_of_a_pick(&self) -> StartAt {
        match self.parts.store.settings().resume {
            ResumePolicy::Never => StartAt::Beginning,
            ResumePolicy::Ask | ResumePolicy::Always => StartAt::Resume,
        }
    }

    /// Goes on to another episode of the show in the same session.
    async fn change_episode(&mut self, episode: EpisodeNumber, start: StartAt) {
        self.change(episode, None, None, start).await;
    }

    /// Goes on to another episode in the same session, or to one file of it, that of `queued` in
    /// its show.
    async fn change(
        &mut self,
        episode: EpisodeNumber,
        file_id: Option<i64>,
        queued: Option<QueueItem>,
        start: StartAt,
    ) {
        self.end_sitting().await;
        self.drop_offer().await;
        let Some(session) = &mut self.session else {
            return;
        };
        tracing::debug!(session = session.id, episode = %episode.0, "another episode");
        let counts_down = matches!(session.phase, Phase::Ended(Some(_)));
        let last = std::mem::replace(&mut session.phase, Phase::Ended(None));
        // Picked by hand outside of it, the range is over.
        if queued.is_some() || !session.range.contains(&episode) {
            session.range.clear();
        }
        session.ending = None;
        let left = match queued {
            Some(item) => session.turn_to(item),
            None => None,
        };
        session.file = File::new(episode, start, file_id);
        session.events_are_old = true;
        if let Some((began, speed)) = left {
            self.remember_speed(began, speed).await;
        }
        if counts_down {
            self.ask_port(PortCommand::Countdown(None)).await;
        }
        if !self.abandon(last).await {
            self.ask_port(PortCommand::Unload).await;
        }
        self.resolve();
    }

    // Commands

    async fn on_key(&mut self, key: MediaKey) {
        let step = f64::from(self.parts.store.settings().seek_small);
        self.command(match key {
            MediaKey::Play => PlayerCommand::Resume,
            MediaKey::Pause => PlayerCommand::Pause,
            MediaKey::Toggle => PlayerCommand::TogglePause,
            MediaKey::Next => PlayerCommand::Next,
            MediaKey::Previous => PlayerCommand::Previous,
            MediaKey::Stop => PlayerCommand::Stop,
            MediaKey::SeekForward => PlayerCommand::SeekBy(step),
            MediaKey::SeekBack => PlayerCommand::SeekBy(-step),
            MediaKey::SeekBy(by) => PlayerCommand::SeekBy(by),
            MediaKey::SeekTo(to) => PlayerCommand::SeekTo(to),
            MediaKey::Volume(volume) => PlayerCommand::SetVolume(volume),
        })
        .await;
    }

    async fn command(&mut self, command: PlayerCommand) {
        let Some(session) = &mut self.session else {
            if command == PlayerCommand::Stop {
                self.dismiss_error();
            }
            return;
        };
        let is_playing = session.is_playing();
        let is_offering = matches!(session.phase, Phase::Ended(Some(_)));
        // A player that cannot be controlled can only be ended.
        if session.launched {
            return self.command_launched(command).await;
        }
        let file = &session.file;
        let to_port = match command {
            PlayerCommand::Stop => {
                session.ending = None;
                return self.finish(None).await;
            }
            PlayerCommand::QueueNext(items) => {
                return self
                    .change_queue(|session| session.put_in_queue(0, items))
                    .await;
            }
            PlayerCommand::QueueLast(items) => {
                return self
                    .change_queue(|session| session.put_in_queue(session.queue.len(), items))
                    .await;
            }
            PlayerCommand::QueuePlay(id) => return self.play_queued(id).await,
            PlayerCommand::QueueRemove(id) => {
                return self
                    .change_queue(|session| {
                        session.queue.retain(|entry| entry.id != id);
                        true
                    })
                    .await;
            }
            PlayerCommand::QueueClear => {
                return self
                    .change_queue(|session| {
                        session.queue.clear();
                        true
                    })
                    .await;
            }
            PlayerCommand::SetSleepTimer(timer) => {
                session.sleep = timer.map(|timer| match timer {
                    SleepTimer::Episode => Sleep::Episode,
                    SleepTimer::Minutes(minutes) => {
                        let minutes = minutes.clamp(1, LONGEST_SLEEP_TIMER);
                        Sleep::Until(Instant::now() + Duration::from_secs(u64::from(minutes) * 60))
                    }
                });
                self.publish();
                // With the episode that has just ended.
                if is_offering && timer == Some(SleepTimer::Episode) {
                    self.offer_next().await;
                }
                return;
            }
            PlayerCommand::CancelAutoNext => {
                if matches!(session.phase, Phase::Ended(_)) {
                    self.finish(None).await;
                }
                return;
            }
            PlayerCommand::Next if is_offering => return self.play_offer().await,
            PlayerCommand::Next => {
                let queued = session.queue.first().map(|entry| entry.id);
                let next = session.neighbour(rules::next);
                if queued.is_some() || next.is_some() {
                    // Also while its stream is replaced.
                    let was_seen = file.sitting.is_some();
                    if was_seen && rules::next_means_watched(file.position, file.duration) {
                        self.mark_watched().await;
                    }
                    if let Some(id) = queued {
                        self.play_queued(id).await;
                    } else if let Some(next) = next {
                        self.go_to(next).await;
                    }
                }
                return;
            }
            PlayerCommand::Previous => {
                if let Some(previous) = session.neighbour(rules::previous) {
                    self.go_to(previous).await;
                }
                return;
            }
            PlayerCommand::PlayEpisode(episode) => return self.go_to(episode).await,
            PlayerCommand::Replay if matches!(session.phase, Phase::Ended(_)) => {
                let (episode, file_id) = (file.episode.clone(), file.file_id);
                return self
                    .change(episode, file_id, None, StartAt::Beginning)
                    .await;
            }
            PlayerCommand::SetQuality(quality) => return self.set_quality(quality).await,
            PlayerCommand::SkipSegment => {
                let offer = file.skips.offer.filter(|_| is_playing);
                if let Some(segment) = offer
                    && !self.player_hangs
                {
                    self.skip(segment).await;
                    self.publish();
                }
                return;
            }

            PlayerCommand::Pause if is_playing => PortCommand::Pause(true),
            PlayerCommand::Resume if is_playing => PortCommand::Pause(false),
            PlayerCommand::TogglePause if is_playing => PortCommand::Pause(!file.paused),
            PlayerCommand::Replay if is_playing => PortCommand::SeekTo(0.0),
            PlayerCommand::SeekTo(to) if is_playing => {
                PortCommand::SeekTo(to.min(file.duration.unwrap_or(f64::MAX)).max(0.0))
            }
            PlayerCommand::SeekBy(by) if is_playing => PortCommand::SeekBy(by),
            PlayerCommand::Pause
            | PlayerCommand::Resume
            | PlayerCommand::TogglePause
            | PlayerCommand::Replay
            | PlayerCommand::SeekTo(_)
            | PlayerCommand::SeekBy(_) => return,

            PlayerCommand::SetVolume(volume) => PortCommand::Volume(volume.min(LOUDEST)),
            PlayerCommand::SetMuted(muted) => PortCommand::Muted(muted),
            PlayerCommand::SetSpeed(speed) => PortCommand::Speed(in_range(speed)),
            PlayerCommand::SetSubtitlesVisible(visible) => PortCommand::SubtitlesVisible(visible),
            PlayerCommand::SetSubtitleDelay(delay) => {
                session.subtitle_delay = delay;
                self.keep(|playback| playback.subtitle_delay = Some(delay))
                    .await;
                PortCommand::SubtitleDelay(delay)
            }
            PlayerCommand::SetSubtitleScale(scale) => {
                let scale = scale.clamp(0.5, 2.0);
                // No event tells it, and the next file needs it.
                session.subtitle_scale = scale;
                PortCommand::SubtitleScale(scale)
            }
            PlayerCommand::SetAudioDelay(delay) => {
                session.audio_delay = delay;
                PortCommand::AudioDelay(delay)
            }
            PlayerCommand::SetMiniPlayer(mini) => {
                session.mini_player = Some(mini);
                PortCommand::SetMiniPlayer(mini)
            }
            PlayerCommand::SetVideoRect(rect) => {
                session.video_rect = Some(rect);
                PortCommand::SetVideoRect(rect)
            }
            PlayerCommand::SetAudioTrack(id) => {
                self.keep_track(AUDIO, id).await;
                PortCommand::SetAudioTrack(id)
            }
            PlayerCommand::SetSubtitleTrack(id) => {
                self.keep_track(SUBTITLES, id).await;
                PortCommand::SetSubtitleTrack(id)
            }
            PlayerCommand::FrameStep if is_playing => PortCommand::FrameStep,
            PlayerCommand::FrameBackStep if is_playing => PortCommand::FrameBackStep,
            PlayerCommand::FrameStep | PlayerCommand::FrameBackStep => return,
            PlayerCommand::SetLoopFile(on) => {
                session.loop_file = on;
                PortCommand::SetLoopFile(on)
            }
            PlayerCommand::AbLoop if is_playing => PortCommand::AbLoop,
            PlayerCommand::AbLoop => return,
            PlayerCommand::SetAspectRatio(ratio) => {
                session.aspect_ratio = ratio.clone();
                PortCommand::SetAspectRatio(ratio)
            }
            PlayerCommand::SetVideoZoom(zoom) => {
                let zoom = zoom.clamp(-1.0, 2.0);
                session.video_zoom = zoom;
                PortCommand::SetVideoZoom(zoom)
            }
            PlayerCommand::SetVideoRotate(deg) => {
                let deg = deg.rem_euclid(360);
                session.video_rotate = deg;
                PortCommand::SetVideoRotate(deg)
            }
            PlayerCommand::SetDeinterlace(on) => {
                session.deinterlace = on;
                PortCommand::SetDeinterlace(on)
            }
            PlayerCommand::SetHardwareDecoding(on) => {
                session.hwdec_active = on;
                PortCommand::SetHardwareDecoding(on)
            }
            PlayerCommand::Screenshot if is_playing => PortCommand::Screenshot,
            PlayerCommand::Screenshot => return,
            PlayerCommand::RefreshStats if is_playing => PortCommand::RefreshStats,
            PlayerCommand::RefreshStats => return,
            PlayerCommand::AddSubtitleFile(path) if is_playing => {
                PortCommand::AddSubtitleFile(path)
            }
            PlayerCommand::AddSubtitleFile(_) => return,
            // Only a player that cannot be controlled leaves the question.
            PlayerCommand::AnswerWatched(_) => return,
        };
        // Only what the user queued is left out: what the session itself sends has to arrive.
        if self.player_hangs {
            tracing::warn!("a command is left out, the player did not answer the one before");
            return;
        }
        self.ask_port(to_port).await;
    }

    async fn command_launched(&mut self, command: PlayerCommand) {
        let Some(session) = &mut self.session else {
            return;
        };
        let asks = matches!(session.phase, Phase::Asking(_));
        match command {
            PlayerCommand::Stop if session.is_playing() => {
                // Its end is not waited for: what it ran is all that can be known.
                if let Some(port) = session.port.clone() {
                    stop(&[port]).await;
                }
                self.on_launched_over().await;
            }
            PlayerCommand::Stop => self.finish(None).await,
            PlayerCommand::AnswerWatched(watched) if asks => {
                if watched {
                    self.mark_watched().await;
                }
                self.finish(None).await;
            }
            _ => {}
        }
    }

    /// A player that cannot be controlled has ended. Where the time it ran does not say that
    /// the episode was watched, the user is asked.
    async fn on_launched_over(&mut self) {
        let counts = self.count_launched().await;
        let Some(session) = &mut self.session else {
            return;
        };
        // Its events have ended, and the end of them must not end the question.
        session.events = None;
        // There may be nothing to mark.
        if counts || session.stored_for().is_none() {
            return self.finish(None).await;
        }
        self.end_sitting().await;
        if let Some(session) = &mut self.session {
            session.phase = Phase::Asking(Instant::now() + ASKS_FOR);
        }
        self.publish();
    }

    /// Marks the episode of a player that cannot be controlled watched, if it has run long
    /// enough for that. True when it has.
    async fn count_launched(&mut self) -> bool {
        let Some(session) = &mut self.session else {
            return false;
        };
        if !session.launched || !session.is_playing() {
            return false;
        }
        session.run_clock();
        let Some(ran) = session.file.sitting.as_ref().map(|clock| clock.ran) else {
            return false;
        };
        let cut = session.file.skips.known.first();
        let length = cut
            .map(|segment| segment.episode_length)
            .filter(|length| *length > 0.0);
        let length = match (length, session.anilist_id) {
            (None, Some(id)) => self.parts.extras.episode_length(id).await,
            (length, _) => length,
        };
        if !rules::ran_long_enough(ran, length) {
            return false;
        }
        self.mark_watched().await;
        true
    }

    async fn set_quality(&mut self, quality: QualityPref) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.quality = quality;
        if matches!(session.phase, Phase::Playing | Phase::Loading(_)) {
            self.publish();
        }
    }

    /// Whether the player has taken it.
    async fn ask_port(&mut self, command: PortCommand) -> bool {
        let Some(session) = &self.session else {
            return false;
        };
        let is_reached = !session.control_lost && !session.launched;
        let Some(port) = session.port.as_ref().filter(|_| is_reached) else {
            return false;
        };
        let answer = tokio::select! {
            biased;
            // What is not saved yet does not wait for a player.
            () = self.closing.cancelled() => return false,
            answer = timeout(PORT_ANSWERS, port.command(command)) => answer,
        };
        match answer {
            Ok(Ok(())) => return true,
            Ok(Err(error)) => tracing::warn!(%error, "the player refused a command"),
            Err(_) => {
                tracing::warn!("the player did not answer a command");
                self.player_hangs = true;
            }
        }
        false
    }

    // Keeping

    /// Whether there was something to save.
    async fn save(&mut self) -> bool {
        let Some(session) = &mut self.session else {
            return false;
        };
        let (mode, stored_for) = (session.mode, session.stored_for());
        let file = &mut session.file;
        file.save_at = Instant::now() + SAVE_EVERY;
        // Nothing says how far a player that cannot be controlled has got: what was saved of
        // the episode stays.
        if session.launched {
            self.store_watched().await;
            return false;
        }
        let (Some(id), Some(_)) = (stored_for, &file.sitting) else {
            return false;
        };
        let position = Position {
            seconds: file.position,
            duration: file.duration,
            mode,
        };
        let store = &self.parts.store;
        let saved = store.save_position(id, &file.episode, position).await;
        // It may have failed before, or had no ID to go under.
        self.store_watched().await;
        saved
    }

    /// Saves at a moment the page is told of.
    async fn save_visibly(&mut self) {
        if self.save().await
            && let Some(session) = &mut self.session
        {
            session.library_changed = true;
        }
    }

    async fn check_watched(&mut self) {
        let threshold = self.parts.store.settings().watched_threshold;
        let reached = self.session.as_ref().is_some_and(|session| {
            let file = &session.file;
            let (at, duration) = (file.position, file.duration);
            !session.launched
                && !file.watched
                && (rules::reaches_threshold(at, duration, threshold)
                    || segments::in_late_outro(&file.skips.fitting, at, duration))
        });
        if reached {
            self.mark_watched().await;
        }
    }

    async fn mark_watched(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.file.watched = true;
        self.store_watched().await;
    }

    async fn store_watched(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        let Some(id) = session.stored_for() else {
            return;
        };
        let file = &mut session.file;
        if !file.watched || file.watched_stored {
            return;
        }
        let store = &self.parts.store;
        let marked = store
            .mark_watched(id, &file.episode, session.mode, file.forgotten)
            .await;
        file.watched_stored = marked.is_some();
        let marked = marked.unwrap_or_default();
        session.library_changed |= marked.changed;
        session.show_finished |= marked.finished;
    }

    /// Saves the position and writes the sitting into the history.
    async fn end_sitting(&mut self) {
        self.save_visibly().await;
        let Some(session) = &mut self.session else {
            return;
        };
        session.run_clock();
        let Some(clock) = session.file.sitting.take() else {
            return;
        };
        if let Some(anilist_id) = session.stored_for() {
            let sitting = Sitting {
                anilist_id,
                episode: session.file.episode.clone(),
                started_at: clock.started_at,
                seconds_watched: clock.ran.as_secs_f64(),
                backend: session.backend,
                mode: session.mode,
                was_local: session.file.local.is_some(),
            };
            session.library_changed |= self.parts.store.end_sitting(sitting).await;
        }
    }

    /// Ends the session, for a reason or because it is over.
    async fn finish(&mut self, error: Option<CommandError>) {
        // A player that still runs is left to the time it has run, without a question.
        self.count_launched().await;
        self.end_sitting().await;
        // The player is not asked to take its words back: the stop takes its window, or the
        // player itself, away, and one that hangs would be waited for twice.
        if let Some(session) = &mut self.session {
            session.file.skips.offer = None;
        }
        self.publish();
        let Some(session) = self.session.take() else {
            return;
        };
        let failed = error.is_some();
        let snapshot = PlayerSnapshot {
            state: match error {
                Some(_) => PlayerState::Error,
                None => PlayerState::Idle,
            },
            error,
            capabilities: Capabilities::default(),
            next_offer: None,
            offer_due: None,
            asks_if_watched: false,
            queue: Vec::new(),
            sleep: None,
            ending: session.ending.filter(|_| !failed),
            ..session.snapshot()
        };

        drop(session.poster);
        drop(session.file.skips);
        // What Moonreel has only started stays open when Moonreel quits, also while it is being
        // started. What it controls is ended by `quit`, which follows then.
        let closing = self.closing.is_cancelled();
        let ports = match session.phase {
            Phase::Loading(Some(work)) => {
                end(work).await;
                // Any of them may have been about to start.
                if closing {
                    Vec::new()
                } else {
                    self.parts.ports.clone()
                }
            }
            phase => {
                // Before the player is asked, which can take a moment: it ends the engine's run.
                drop(phase);
                let stays = closing && session.launched;
                Vec::from_iter(session.port.filter(|_| !stays))
            }
        };
        stop(&ports).await;
        let store = &self.parts.store;
        let settings = store.settings();
        // A player may go further in its own window than the settings do.
        let (volume, speed) = (session.volume.min(LOUDEST), in_range(session.speed));
        let (began_volume, began_speed) = session.began_with;
        // A setting changed while the session ran is the later word, and stays.
        if settings.volume == began_volume && volume != began_volume.min(LOUDEST) {
            store.remember_volume(volume).await;
        }
        self.remember_speed(began_speed, speed).await;

        let code = snapshot.error.as_ref().map(|error| error.code.as_str());
        tracing::info!(
            session = session.id,
            error = code,
            "the playback session is over"
        );
        self.set_snapshot(Some(snapshot));
    }

    /// For the shows that have no speed of their own, where the settings want that.
    async fn remember_speed(&self, began: f64, speed: f64) {
        let store = &self.parts.store;
        let settings = store.settings();
        if settings.remember_speed && settings.speed == began && speed != in_range(began) {
            store.remember_speed(speed).await;
        }
    }

    /// The error of the last session has been read.
    fn dismiss_error(&self) {
        self.snapshots.send_if_modified(|current| match current {
            Some(snapshot) if snapshot.state == PlayerState::Error => {
                snapshot.state = PlayerState::Idle;
                snapshot.error = None;
                true
            }
            _ => false,
        });
    }
}

/// As the settings allow it.
fn in_range(speed: f64) -> f64 {
    speed.clamp(0.5, 2.0)
}

/// The local file of the episode and the known episodes of its show.
fn source_of(parts: &PlayerParts, session: &Session) -> Work<Result<Source, CommandError>> {
    let store = parts.store.clone();
    let (show, mode) = (session.show, session.mode);
    let episode = session.file.episode.clone();
    let file_id = session.file.file_id;
    let knows_playback = session.playback.is_some();
    work(async move {
        let playback = match show.anilist_id() {
            _ if knows_playback => None,
            Some(id) => Some(store.show_playback(id).await),
            None => Some(ShowPlayback::default()),
        };
        if let Some(fid) = file_id {
            let Some(file) = store.local_file_by_id(fid).await? else {
                return Err(PlayerError::FileMissing.into());
            };
            let list = match show.anilist_id() {
                Some(id) => store.known_episodes(id, &episode, mode).await,
                None => Vec::new(),
            };
            return Ok(Source {
                file,
                list,
                playback,
            });
        }
        let Some(id) = show.anilist_id() else {
            return Err(PlayerError::FileMissing.into());
        };
        let Some(file) = store.local_file(id, &episode, mode).await? else {
            return Err(PlayerError::FileMissing.into());
        };
        let list = store.known_episodes(id, &episode, mode).await;
        Ok(Source {
            file,
            list,
            playback,
        })
    })
}

async fn stop(ports: &[Arc<dyn PlayerPort>]) {
    for port in ports {
        if timeout(PORT_ANSWERS, port.stop()).await.is_err() {
            tracing::warn!("the player did not stop in time");
        }
    }
}

/// Gives the file to the first back end that starts. One that is None is not in this build.
async fn start_first(
    ports: Vec<(Backend, Option<Arc<dyn PlayerPort>>)>,
    media: Media,
    wants_flatpak: bool,
) -> Result<Started, CommandError> {
    let mut failed = None;
    let mut reasons = Vec::new();
    let mut mpv = None;
    for (backend, port) in ports {
        if backend == Backend::Mpv {
            mpv.clone_from(&port);
        }
        let reason = match port {
            Some(port) => match port.load(media.clone()).await {
                Ok(events) => {
                    return Ok(Started {
                        port,
                        events,
                        failed,
                    });
                }
                Err(error) => error.to_string(),
            },
            None => "not in this build".into(),
        };
        let error = PlayerError::BackendStartFailed {
            backend,
            detail: reason,
        };
        tracing::warn!(%error, "trying another player");
        reasons.push(error.to_string());
        failed.get_or_insert(backend);
    }
    let detail = reasons.join("; ");
    let mut error = CommandError::from(PlayerError::NoBackend { detail });
    // What can be done about it is known for mpv alone.
    if let Some(port) = mpv {
        let reason = match port.info().await.reason {
            // With the Flatpak asked for, no other mpv is looked for.
            Some(Unavailable::NotInstalled) if wants_flatpak => "flatpak_missing",
            Some(Unavailable::NotInstalled) => "not_installed",
            Some(Unavailable::TooOld) => "too_old",
            Some(Unavailable::InitFailed) => "init_failed",
            None => "not_started",
        };
        error = error.with_param("reason", reason);
        // Installing changes nothing where a copy is there already.
        if reason == "not_installed"
            && let Some(install) = distro::install_command().await
        {
            error = error
                .with_param("command", install.command)
                .with_param("family", install.family);
        }
    }
    Err(error)
}

/// Whole minutes until a sleep timer ends, rounded up.
pub(super) fn minutes_left(due: Instant) -> u16 {
    let left = due.saturating_duration_since(Instant::now()).as_secs_f64();
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let minutes = (left / 60.0).ceil() as u16;
    minutes
}

/// Whole seconds until a countdown ends, rounded up.
pub(super) fn seconds_left(due: Instant) -> u8 {
    let left = due.saturating_duration_since(Instant::now()).as_millis();
    u8::try_from(left.div_ceil(1000)).unwrap_or(u8::MAX)
}
