# 5. Player

Decision [D6](17-decisions.md#d6-player-in-window-and-external-both-settled): Moonreel
plays video in its own window by default, and any play can go to an external player
instead. Every play is a local file from the library of
[04](04-local-library.md): nothing is fetched to be played.

`crates/player` owns one playback session at a time and exposes one interface, with
several back ends behind it. It knows neither the window nor Tauri: the host hands it a
video surface, a store and the settings ([03](03-architecture.md#modules)).

## Back ends

| ID | What it is | Control |
|---|---|---|
| `embedded` | libmpv drawing into Moonreel's own window | Full |
| `mpv` | An external mpv, steered over its JSON IPC socket | Full |
| `vlc` | External VLC | Launch only |
| `syncplay` | External Syncplay | Launch only |
| `custom` | The user's own command, with placeholders | Launch only |

"Launch only" means: Moonreel starts the program with the right arguments and learns
only when the process ends.

Every build has all five; no build feature leaves one out. `player_list_backends()`
answers with one `BackendInfo` for each back end that is listed: `backend`, `available`,
`path`, `version`, `reason` (`not_installed`, `too_old` or `init_failed`), `control`
and `used`. `custom` is listed only while `players.custom_command` is not empty.

| Back end | Available when |
|---|---|
| `embedded` | libmpv gave a handle. The check runs once, at the first `player_list_backends()`, and its answer is kept for the run. Never while `playback.embedded_disabled_reason` holds a text |
| `mpv` | An mpv of version 0.35.0 or newer was found: the file of `players.mpv_path`, else `mpv` on `PATH`, else the Flatpak `io.mpv.Mpv`. With `players.mpv_flatpak` on, only the Flatpak counts |
| `vlc`, `syncplay` | The program was found on `PATH` or at `players.vlc_path` / `players.syncplay_path` |
| `custom` | A command is set |

`used` marks the one back end a play without a choice of its own would start with: the
first available one in the order below, counted from `playback.default_backend`.

### Which back end a play uses

1. The back end named in the request ("Play with…"), if any.
2. Otherwise `playback.default_backend`. The default is `embedded`.
3. If that back end fails to start: the others of the order `embedded`, `mpv`, `vlc`, in
   that order. `syncplay` and `custom` are never a fallback, only a first choice.
4. If a later one took the file: a warning toast `player.backend_start_failed` with the
   params `backend` (the first that failed) and `used`.
5. If none started: the session ends with `player.no_backend`.

Nothing is asked before a start: a back end counts as unavailable when its start fails.
The session keeps the back end that started, so the following episodes begin with it.

## The interface

These are the types that cross IPC, as `crates/player/src/types.rs` defines them. The
generated TypeScript is in `src/api/bindings/`.

```
PlaybackRequest {
  show: WantedShow            // { anilist: id } or { local: id }
  title: String               // the title to display
  episode: EpisodeNumber      // text: "1", "12", "12.5"
  mode: Mode                  // see "Fields without an effect"
  quality: QualityPref        // see "Fields without an effect"
  start: StartAt              // resume | beginning | { seconds: f64 }
  backend: Option<Backend>    // from "Play with…"; otherwise the setting decides
  queue: Vec<EpisodeNumber>   // a range that holds `episode`; empty without a range
  file_id: Option<i64>        // one exact file: a variant, an extra, a file without a match
}

PlayerCommand =
    Pause | Resume | TogglePause
  | SeekTo(seconds) | SeekBy(seconds)
  | SetVolume(0..=100) | SetMuted(bool) | SetSpeed(f64)
  | SetSubtitlesVisible(bool) | SetSubtitleDelay(seconds) | SetSubtitleScale(f64)
  | SetAudioDelay(seconds)
  | SkipSegment                               // to the end of the segment on offer
  | Next | Previous | Replay | PlayEpisode(EpisodeNumber)
  | CancelAutoNext | Stop
  | QueueNext([QueueItem]) | QueueLast([QueueItem])     // see "The queue"
  | QueuePlay(entry id) | QueueRemove(entry id) | QueueClear
  | SetSleepTimer(Option<SleepTimer>)         // Episode | Minutes(1..=600)
  | AnswerWatched(bool)                       // launch only: was it watched?
  | AddSubtitleFile(path)                     // embedded and mpv
  // embedded only:
  | SetVideoRect(Option<VideoRect>) | SetMiniPlayer(bool)
  | SetAudioTrack(Option<id>) | SetSubtitleTrack(Option<id>)
  | FrameStep | FrameBackStep | SetLoopFile(bool) | AbLoop
  | SetAspectRatio(String)                    // "-1" for the file's own, "16:9", "4:3", …
  | SetVideoZoom(f64) | SetVideoRotate(degrees)
  | SetDeinterlace(bool) | SetHardwareDecoding(bool)
  | Screenshot | RefreshStats
  | SetQuality(QualityPref)                   // see "Fields without an effect"

PlayerSnapshot {
  session_id: u64             // the same from one play to the next episode of it
  backend: Backend
  capabilities: Capabilities  // control, position, seek, volume, speed, subtitles,
                              // quality_switch, overlay_ui, mini_player
  state: Idle | Resolving | Loading | Playing | Paused | Buffering | Ended | Error
  anilist_id: Option<AnilistId>
  title: String
  episode: EpisodeNumber
  position: f64
  duration: Option<f64>
  paused: bool
  volume: u8
  muted: bool
  speed: f64
  subtitles_visible: bool
  start: StartAt              // what another play of this episode asks for to go on from here
  next_offer: Option<NextOffer>       // { episode, seconds, queued } while the countdown runs
  asks_if_watched: bool               // launch only, after the player closed early
  segments: Vec<SkipSegment>          // { kind, start, end }, fitted to this file
  skip_offer: Option<SkipSegment>
  has_next: bool
  has_previous: bool
  range: Option<EpisodeRange>         // { first, last }
  queue: Vec<QueueEntry>              // { id, item: { show, title, episode, mode, file_id } }
  sleep: Option<SleepTimer>           // with the minutes left
  ending: Option<Ending>              // Finished | Asleep: over, and nobody stopped it
  error: Option<CommandError>         // with a state other than Error: what no longer works
  // filled by embedded only:
  tracks: Vec<TrackInfo>              // { id, kind: video|audio|sub, title, lang, codec, selected }
  chapters: Vec<ChapterInfo>          // { index, title, time }
  audio_delay: f64
  subtitle_delay: f64
  subtitle_scale: f64
  loop_file: bool
  deinterlace: bool
  hwdec_active: bool
  aspect_ratio: String
  video_zoom: f64
  video_rotate: i64
  stats: Option<MediaStats>           // width, height, codecs, fps, hwdec, dropped frames
  // and the fields of "Fields without an effect"
}
```

There is no fullscreen command. Fullscreen belongs to the window, which the page asks for
itself; the page then gives the video the whole window with `SetVideoRect(None)`.

Capabilities by back end:

| | control | position | seek | volume | speed | subtitles | overlay_ui | mini_player |
|---|---|---|---|---|---|---|---|---|
| `embedded` | yes | yes | yes | yes | yes | yes | yes | yes |
| `mpv` | yes | yes | yes | yes | yes | yes | no | no |
| `vlc`, `syncplay`, `custom` | no | no | no | no | no | no | no | no |

All are false while no player has started yet, after the connection to mpv is lost, and
for a file that was only launched. The page hides or disables controls by them. Commands
the back end does not support are accepted and ignored. A command outside its state
(a seek while nothing plays) does nothing.

Limits the session applies: `SeekTo` stays within the file, `SetVolume` at most 100,
`SetSpeed` and `SetSubtitleScale` 0.5 to 2.0, `SetVideoZoom` −1.0 to 2.0.

### Fields without an effect

These are left from the time episodes came as streams. They cross IPC and do nothing;
they go when the types are next changed.

| Field | What it holds today |
|---|---|
| `PlaybackRequest.mode`, `PlayerSnapshot.mode` (`sub`, `dub`) | Echoed, and written beside each saved position and history row. Never used to find the file |
| `PlaybackRequest.quality`, `PlayerSnapshot.quality_wanted`, `SetQuality` | Kept and echoed. Nothing reloads |
| `PlayerSnapshot.quality` | The resolution the scanner read from the file's name, or empty |
| `qualities`, `quality_fallback`, `buffered_until` | Always `[]`, `false` and null |
| `is_local_file`, `subtitles_available` | True once the file is found |
| `Capabilities.quality_switch` | True for `mpv`, false elsewhere; nothing switches |
| The settings `playback.mode` and `playback.quality` | Stored; the page sends them with each request, and the host reads neither |
| The error codes `player.load_failed` and `player.stream_failed` | Defined, never produced |

## What the player is given

A play names a show and an episode, or one file.

| Request | The file |
|---|---|
| With `file_id` | That row of `local_files`. The only way to play a variant, an extra or a file of a group without an AniList ID |
| Without | Needs an AniList ID. Among the show's files that are neither marked missing nor extras, in the order of episode and then path: the first whose episode is the one asked for, or whose kind is `movie` when episode `1` is asked for. Of several files for one episode, the one whose path sorts first plays |

The file must exist on disk as a regular file. If it does not, its row is marked missing
(in the database only) and the session ends with `player.file_missing`. The mark is
taken away by the next scan that sees the file, never by the player.

Subtitle files:

- The primary one is the sidecar the scanner stored for the file, if it still exists.
- Beside it, every file of the same folder with the extension `ass`, `ssa`, `srt` or
  `vtt` whose name is the video's name, or begins with it and a dot (`Show - 01.eng.srt`),
  in the order of their paths. Without a stored sidecar, the first of them is the primary.
- `embedded` and `mpv` get all of them. VLC, Syncplay and the custom command get the
  primary one only.

Moonreel never lets a player look for subtitle files by itself (`sub-auto=no`,
`--no-sub-autodetect-file`), so what plays is what the library shows.

The title handed to players is `<title> Episode <n>`.

## A playback session, step by step

One task owns the session. `player_play(request)` answers at once with the session ID;
how the play goes is told by snapshots.

1. A running session is ended first: its position is saved, its history row written, its
   player stopped. There is one session at a time.
2. `Resolving`: the file is looked up as above. In the same step the episode list of the
   session is read: the show's local files that are neither missing nor extras, by
   episode. Next and Previous are neighbours in that list, never "the number plus one",
   so after episode 2 may come episode 5. A play by `file_id` of a show without an
   AniList ID has no list.
3. Meanwhile, and without holding the play up: the poster for the media controls and the
   skip times ([below](#skip-segments-aniskip)), for shows with an AniList ID.
4. The start position is decided ([rules](#resume-watched-and-next-the-rules)).
5. `Loading`: the back end is started ([order](#which-back-end-a-play-uses)) and given
   the file, its subtitle files, the start position, and volume, mute, speed, subtitle
   visibility and subtitle size.
6. `Playing`: from the first picture on. `Paused` and `Buffering` follow the player.
   The page hears every change, and a moving position at most once a second.
7. The position is saved every 5 s while playing, and at once when a pause begins, when
   a jump has ended, on a failure and when the episode is left. A save needs an AniList
   ID and a first picture.
8. At the end of the file, or on a command, the session moves on
   ([rules](#resume-watched-and-next-the-rules)) or ends.
9. At the end of the session the state is `Idle`, or `Error` with the error; the player
   is stopped; volume and speed are stored (below).

One row of history is written for each sitting: from the first picture of an episode to
the moment the episode or the session ends. It holds the seconds really played: pauses
and buffering are left out. An episode that never showed a picture leaves no trace.

A file that ends before its end, or that the player cannot load, ends the session with
`player.file_failed`. Nothing is tried again by itself.

Inside one session, across its episodes, these stay: the back end, volume, mute, speed,
subtitle visibility and size, the range, the queue and the sleep timer. When the session ends, the
volume is written to `playback.volume` and, with `playback.remember_speed`, the speed to
`playback.speed`, each only if it changed and the setting was not changed meanwhile. A speed that is
kept for a show ([below](#what-is-kept-for-a-show)) is not written there.

Shows without an AniList ID play, and nothing more: no saved position, no watched mark,
no history row, no skip times. If such a show gets its ID while it plays, the session
takes the ID and goes on from there with all of it. What was chosen for its playing before
that wins over what is kept for the show.

An extra (an opening, a trailer) plays the same way, also in a show with an AniList ID: it
has no episode number of its own, and would leave its traces on an episode. No episode comes
before or after it.

A player that does not answer within 2 s is taken to hang: commands of the user that go
to it are dropped until the queue is empty, while Stop, Next, Previous and what the
session itself sends still work.

### Resume, watched and next: the rules

| Rule | Value | Setting |
|---|---|---|
| A saved position is worth resuming | It is over 30 s and under the watched threshold of a known length | `playback.watched_threshold` |
| Who asks | The page, before the play: `playback.resume` is `ask` (default), `always` or `never`. See [02](02-screens-and-flows.md#resume-prompt). Inside a session, a new episode resumes unless the setting is `never` | `playback.resume` |
| A start at or behind the end | Begins at 0. The file is loaded once more when the player reports its length | Fixed |
| Watched: by position | The position reaches the threshold: 85 % by default, 50 to 95 | `playback.watched_threshold` |
| Watched: by the outro | The position reaches an outro that begins after 70 % of the file | Fixed |
| Watched: by Next | Next is pressed past 50 % | Fixed |
| Watched: by the end | Always at a real end, and when an outro that reaches the end is skipped | Fixed |
| A real end | Not more than 5 % of the length, and at most 10 s, are missing. An unknown length is never a real end | Fixed |
| Next episode | The first of the queue; else the next entry of the session's list, if `playback.auto_next` is on | `playback.auto_next` |
| Countdown | `playback.auto_next_seconds`: 10 by default, 0 to 30. With 0 the next episode starts at once | |
| After the last episode with a file | The session ends | |

A watched mark is set once and never taken away by playing. With it, in one transaction:

- a show that is on no list is added as Watching, with today as its start
  (`library.auto_add`);
- Planning and Paused become Watching; Dropped stays;
- the progress count is brought up to date;
- the show becomes Completed (`library.auto_complete`) when this was its last episode.

Then the page is told (`moonreel://library/changed`) and, with `trackers.push_on_watch`,
the connected trackers are sent the show ([08](08-metadata-and-trackers.md)). A mark that
could not be stored is written again at every save.

During the countdown the state is `Ended` and `next_offer` holds the episode and the
seconds left, and `queued` the entry where it comes from the queue. `Next` plays it now,
`CancelAutoNext` ends the session. The next episode starts from the beginning; one from the queue
starts as the resume setting says.

A session that ends by itself says so in `ending`: `Finished` after a real end with nothing to
follow, `Asleep` by the sleep timer. Stop, Cancel and an error leave it empty.

### Range play

`queue` holds the episodes of a range, the one asked for among them (a queue without it
is no range). After each, the next of the queue follows, whatever `playback.auto_next`
says, and after the last the session ends. Moving by hand to an episode of the range
keeps it; moving outside drops it. A player that turns out to be launch only ends the
range after its first episode, with the toast `player.range_ended`.

### The queue

What the user picked to come next, of any show. It belongs to the session and is not stored: it
is there while something plays, goes over to a play that takes the place of the running one, and is
empty after Stop or the end.

- `QueueNext` puts episodes at its front, `QueueLast` at its end. It holds 100; what is over that
  is left out, with the toast `player.queue_full`.
- Its first entry comes before the show's own next episode, and also with `playback.auto_next` off.
  `QueuePlay` starts an entry at once.
- Episodes that are added during a range make the rest of the range part of the queue, and the
  range ends.
- A change during the countdown starts the countdown anew, with what is next now.
- A shuffle is a queue too: the page draws the order and sends it.
- A player that is only started never says that a file has ended, so the page offers no queue then.

### The sleep timer

`Episode` ends the session once this episode is over, whatever waits in the queue. `Minutes` ends it
in the middle of one; the position is saved, as with Stop. The timer goes with the session, from one
episode to the next.

### What is kept for a show

The audio track, the subtitle track or none, the subtitle delay and the speed, once the user changes
them while the show plays (`show_playback_prefs`, [07](07-data-and-storage.md#schema)). The next file
of the show starts with them, before the settings of the player.

Tracks are kept by language and title, since their numbers differ from file to file. The track with
both is taken; else one of that language; else one of that title; else the player's own choice
stays. With external mpv only the delay and the speed are set. A show without an AniList ID keeps
nothing. `player_forget_playback` forgets all of it.

## External mpv (`mpv`)

### Starting

```
mpv <flags from settings> <players.mpv_extra_args>
    --idle=yes
    --force-window=immediate --keep-open=no
    --script-opts-append=autoload-disabled=yes
    --autocreate-playlist=no                  from mpv 0.39.0 on
    --no-terminal
    --input-ipc-server=<socket>
```

- The user's flags come first and Moonreel's last, since mpv lets the last one win.
- Flags from settings: `--alang` and `--slang` (`playback.audio_language`,
  `playback.subtitle_language`), `--sub-color` and `--sub-border-size`
  (`playback.subtitle_color`, `playback.subtitle_outline`).
- An entry of `players.mpv_extra_args` must begin with a dash. `--`, `--{` and `--}` are
  refused when the setting is stored and left out when mpv starts.
- The user's own `mpv.conf` and scripts apply.
- If mpv ends at once with the extra flags, it is started once more without them.
- The socket is `<runtime dir>/moonreel/mpv-<pid>-<n>.sock`, or under the cache folder
  where the system gives no runtime dir. Its folder is made with mode `0700` and refused
  when it is a link or belongs to someone else.
- Moonreel waits up to 5 s for the socket. No socket means the start failed, and the
  next back end of the order is tried.
- The environment is Moonreel's own without what an AppImage adds.

The Flatpak of mpv is started as
`flatpak run --filesystem=<socket folder> io.mpv.Mpv …`. If it makes no socket within
5 s, the file is played by it launch only: every value below becomes a flag on its
command line, and the rules of the [launch-only back ends](#launch-only-back-ends-vlc-syncplay-custom)
apply.

One mpv is kept and used for the next file while the program, its version and the flags
are the same. Stopping takes the picture away and leaves mpv idle; after 10 minutes of
that it is told to quit. A stop that mpv does not follow within 700 ms ends in `quit`,
and 1 s later the process is killed. At app exit mpv is told to quit.

### Protocol

One JSON object per line. Each request carries a `request_id` and waits at most 5 s for
its answer.

Before every `loadfile`, these properties are written, in this order:

| Property | Value |
|---|---|
| `sub-files` | The subtitle files. With none: what the user's mpv had at its start |
| `force-media-title` | `<title> Episode <n>` |
| `start` | The seconds, or `none` |
| `resume-playback` | `false`: the position is Moonreel's |
| `aid`, `sid` | `auto` |
| `sub-visibility`, `sub-scale`, `sub-delay`, `audio-delay`, `volume`, `mute`, `speed`, `pause` | The session's values |

Then `force-window` is set to `immediate`, the keys below are bound, and the file is
loaded: `loadfile <path> replace` with the one option `sub-auto=no`. A resume is the
`start` property, never a seek after loading. Where the user's mpv has
`reset-on-next-file` set, Moonreel stops the file before and waits until it is gone
before it writes the properties.

Observed properties: `time-pos`, `duration`, `demuxer-cache-time`, `paused-for-cache`,
`pause`, `volume`, `mute`, `speed`, `sub-visibility`. The answer to `loadfile` names the
file by its `playlist_entry_id`; `start-file` and `end-file` count only with that ID.

| mpv says | The session hears |
|---|---|
| `file-loaded` | Loaded |
| `playback-restart` | The first picture; after a `seek`, the end of the jump |
| `end-file` with `eof` | End of file |
| `end-file` with `error` | Failed, with mpv's reason |
| `end-file` with anything else that Moonreel did not ask for | The player was closed: the session ends |
| The connection ends while the process runs on | Control is lost: `error` becomes `player.ipc_lost`, the capabilities go, the state stays, no more commands are sent |
| The process ends | The session ends |

Commands are `set_property` for pause, volume, mute, speed, subtitle visibility, delay
and size, and audio delay; `seek <t> absolute|relative`; `sub-add <path> select`; and
`stop`. What only the in-window back end can do is answered and ignored.

### Skipping and next inside mpv's own window

In external mpv there is no page over the video, so Moonreel uses mpv's own means.

| What | How |
|---|---|
| Keys | `keybind <key> "script-message moonreel <next\|skip\|cancel-next>"`. Next and Skip are bound at the first file and given back at stop. Cancel is bound only while a countdown runs. The command a key had before is put back |
| The keys | `players.mpv_key_skip` (`TAB`), `players.mpv_key_next` (`Shift+n`), `players.mpv_key_cancel_next` (`ESC`). A name mpv does not know is refused when the setting is stored |
| Skip hint | `show-text` for 5 s when a segment comes on offer, with the key in it |
| Countdown | `show-text` once a second, with the episode, the seconds and the key |
| Segments | Written to `chapter-list`, so mpv's seek bar shows them. This replaces the file's own chapters for that file |

The texts come from the page (`host.mpv.*` in `common.json`,
[14](14-i18n-and-accessibility.md#strings-used-outside-the-page)); until a page has sent
them, nothing is shown.

With a controller, the host steers external mpv directly
([14](14-i18n-and-accessibility.md#input-modes)).

## In-window back end (`embedded`)

libmpv (`libmpv2` with its render API) plays the file and draws it into the window,
under the page. The packages depend on the system's libmpv.

The handle is made at the first play and kept until the app ends. Its options:
`vo=libmpv`,
`video-sync=audio`, `keep-open=yes`, `keep-open-pause=no`, `idle=yes`, `osc=no`, `input-default-bindings=no`,
`input-vo-keyboard=no`, `cursor-autohide=no`, `ytdl=no`, `sub-auto=no`, `audio-client-name=Moonreel`, and
`config=yes` only with `playback.embedded_load_mpv_conf` (read when the handle is made,
so a change counts from the next start of Moonreel). With `keep-open` the last frame stays under
what the page offers next, and mpv sends no `end-file`: the end of a file is `eof-reached`.

Before each `loadfile` the same values as for external mpv are set as properties, with the
settings for decoding (`hwdec` is `auto-safe`, or `no`), subtitles and languages, and the A-B loop is cleared. An empty language is
set too, unless the user's `mpv.conf` is loaded. At the end of a session loop, zoom, rotation, aspect
ratio and deinterlacing go back to what they were when the handle was made: it outlives the session.
Subtitle files are added after the file has loaded (`sub-add`), the primary one selected.

libmpv's events are read on a thread of their own and passed to the session. Besides
what external mpv reports, the in-window back end tells the tracks, the chapters, the
delays, loop, deinterlacing, zoom, rotation, the decoder in use and the figures of the
media info overlay.

`playback.embedded_disabled_reason`: while it holds a text, the back end is unavailable
and the order falls through to the next. Nothing in Moonreel writes it today.

### The video surface

On Linux, WebKitGTK cannot show a native video surface through a hole of its own, so the
host rebuilds the window's widgets once, when the window is made
(`src-tauri/src/video_surface.rs`):

- A `GtkOverlay` takes the place of the web view. Its child is a `GtkGLArea`, and the
  web view lies over it.
- libmpv's render context is bound to the GL area's context when the area is realized,
  and dropped, with that context current, when it is unrealized or the app exits.
- A file is loaded only once the host has said that the render context is there. libmpv
  opens its video output while it loads: without the context 0.42 plays on without a
  picture, and 0.37 (Ubuntu 24.04) fails. A surface that fails, or says nothing for 5 s,
  counts as a back end that did not start, so the next one is tried.
- libmpv says when a frame is ready; the host then queues one redraw of the GL area on
  GTK's main thread. A second notice before that redraw adds nothing.
- OpenGL functions are looked up through EGL or GLX, by the display in use, and then in
  the GL libraries directly.
- `LC_NUMERIC` is set to `C` before anything else and again where GTK may have changed
  it: libmpv refuses to start otherwise.

Where the video shows is the page's business:

| | The page | The host |
|---|---|---|
| The hole | While an in-window session runs, `<html>` carries `data-video-active`, and `html` and `body` have no background. The video stage of the watch screen is transparent; everything else keeps its own background | While the surface is shown, the web view's own background is fully transparent. Otherwise it is the canvas colour of the theme |
| The stage | Sends `SetVideoRect` with the stage's rectangle in the window: when it mounts, on every resize, and on scroll. `None` in fullscreen | Places the GL area there by its margins and size. `None` fills the window |
| The mini player | Leaving the watch screen sends `SetMiniPlayer(true)`. The shell then carries the class `mini-player-cutout`, which cuts a window of 320×180 px out of it, 16 px from the right and the bottom | Places the GL area in the same corner at the same size. Rectangles are ignored meanwhile. The surface is moved, not made anew |

Because the page is drawn over the video, nothing with a `backdrop-filter` and no opaque
background may lie over the stage.

Stopping hides the surface and keeps the handle.

### Player UI

The watch screen (`/watch`) is the interface of this back end: its controls, menus and
keys are in [02](02-screens-and-flows.md#player) and
[14](14-i18n-and-accessibility.md#keyboard-shortcuts). The page draws the skip button and
the next-episode card itself, from `skip_offer` and `next_offer`.

### Things mpv normally does that the host must do

- **Screen awake.** While an in-window session plays, loads or buffers, the host holds
  an inhibition at `org.freedesktop.ScreenSaver`. It is given back two minutes into a
  pause, and at once when the session ends. Without that service nothing is held.
  External players look after this themselves.
- **Screenshots.** `Screenshot` writes a PNG with the subtitles to
  `$XDG_PICTURES_DIR/Moonreel`, else `~/Pictures/Moonreel`, and tells it with the toast
  `player.screenshot_saved`.
- **Cursor.** The page hides it with the controls.

## Launch-only back ends (`vlc`, `syncplay`, `custom`)

```
vlc --no-one-instance --play-and-exit --meta-title=<title>
    [--start-time=<seconds>] --no-sub-autodetect-file [--sub-file=<subtitles>] <file>

syncplay <file> -- --sub-auto=no [--sub-file=<subtitles>]
    --force-media-title=<title> [--start=<seconds>]
```

The custom command is `players.custom_command`: the program, then its arguments. Each
argument stays one argument, whatever a value holds.

| Placeholder | Value |
|---|---|
| `{url}` | The path of the file |
| `{subtitle}` | The primary subtitle file, or empty |
| `{title}` | The show's title |
| `{episode}` | The episode |
| `{referer}`, `{origin}`, `{audio}` | Always empty; kept so that an older command still runs |

An argument that is nothing but a placeholder without a value is left out. There is no
placeholder for the start position, which is why the page does not ask about resuming
before it plays with the custom command.

Rules for all three:

- The program is started detached: Moonreel does not end it when it exits.
- A program that ends within 2 s with an error code, or by a signal, did not start: the
  next back end of the order is tried. One that ends within 2 s without an error counts
  as started, since it may have handed the file to a copy that was running.
- While it runs the state is `Playing`, with no position and no controls but Stop. Stop
  asks the program to end and kills it 2 s later.
- No position is saved. One that was saved before stays.
- **Watched.** The time the player ran is measured on a clock that does not jump. If it
  ran for 70 % of the episode's length, the episode is marked watched. The length is the
  one AniSkip gave, else AniList's, else 24 minutes.
- If it ran for less, and the show has an AniList ID, the session asks
  (`asks_if_watched`): the bar shows "Mark Episode N as watched?" for 30 s.
  `AnswerWatched` settles it; no answer leaves the episode unmarked.
- There is no automatic next episode and no range.

## Skip segments (AniSkip)

Segments are intros, outros and recaps of the file that plays. They come from two places:

1. **The file's chapters**, in the in-window back end. A chapter counts when its title,
   or the first word of it, is one of `op`, `ncop`, `opening`, `intro`; `ed`, `nced`,
   `ending`, `outro`; `recap`, `previously`, `last time` (and a few longer forms such as
   `opening theme`), and it lasts 5 s to 300 s.
2. **AniSkip**, with `playback.skip_times` on, for shows with an AniList ID that have a
   MyAnimeList ID, and episodes with a whole number. It is asked when the episode is
   found and once more when the player reports the length; playing never waits for it.
   Answers are kept for 30 days, and "none" for one day.

For each sort (intro, outro, recap) the chapters win; AniSkip fills what they leave open.

AniSkip's times belong to a cut of some length. They are fitted to the file:

| Difference of the two lengths | Then |
|---|---|
| Up to 5 s | Used as they are |
| 5 s to 30 s | Shifted by the difference |
| 30 s or more | Not used |

A segment is kept when at least 5 s of it lie inside the file.

- **Offer.** A segment is on offer from its start until 1 s before its end, while the
  session plays under control and no jump is under way. The page hears
  `moonreel://player/skip-offer` and sees `skip_offer` in the snapshot; external mpv
  shows its hint.
- **Skip.** `SkipSegment`, or the key in mpv, jumps to the segment's end. An outro that
  ends within 5 s of the end of the file ends the episode instead: watched, then next.
- **Automatic.** `playback.auto_skip_intro`, `playback.auto_skip_outro` and
  `playback.auto_skip_recap` (all off by default) skip without asking, each sort once in
  an episode, never while paused. A segment the user jumped into by hand is only offered.

## OS media controls

Through MPRIS (the `souvlaki` crate), for sessions under control: title, "Episode N" as
the artist, the cached poster, length, position, playing or paused, and volume. Play,
pause, toggle, next, previous, stop, seek and set-position requests are followed.
Without a session bus one line is logged and playback goes on. Launch-only players
publish their own.

## Errors

| Code | When | What follows |
|---|---|---|
| `player.no_backend` | Every back end of the order failed to start. `reason` says why external mpv did not: `not_installed`, `flatpak_missing`, `too_old`, `not_started`. With `not_installed` and a known distribution, `command` and `family` name the install command | The session ends in `Error` |
| `player.backend_start_failed` | A back end failed and a later one took the file | A warning toast only; the play goes on |
| `player.file_missing` | No file for the request, or the file is not on disk | The row is marked missing; the session ends in `Error` |
| `player.file_failed` | The player could not load the file, or the file ended before its end | The position is saved; the session ends in `Error` |
| `player.ipc_lost` | The connection to external mpv ended while mpv runs on | In `snapshot.error`, with the state unchanged and without controls |

The wording of each code is in the [catalogue](10-errors-and-recovery.md#catalogue), and
where the page shows it in [02](02-screens-and-flows.md#external-playback). `Stop` after
an error clears it: the state becomes `Idle`.

## Commands and events

| Command | Meaning |
|---|---|
| `player_play(request)` | Ends the running session and starts another. Answers at once with the session ID |
| `player_command(command)` | Queues a `PlayerCommand` for the session |
| `player_state()` | The snapshot now. Null before the first session |
| `player_list_backends()` | The back ends, as [above](#back-ends) |
| `player_show_playback(anilist_id)` | [What is kept](#what-is-kept-for-a-show) for the show, or null |
| `player_forget_playback(anilist_id)` | Forgets it, for the running session too |
| `player_pick_subtitle()` | Opens a file dialog in the host and adds the chosen subtitle file to the playing video. `false` when the dialog was closed |

| Event | Payload | When |
|---|---|---|
| `moonreel://player/state` | `PlayerSnapshot` | On every change; a moving position at most once a second |
| `moonreel://player/next-offer` | `NextOffer` | Once, when a countdown starts |
| `moonreel://player/skip-offer` | `SkipSegment` | When a segment comes on offer |

The player also causes `moonreel://library/changed` (a position or a mark was stored)
and `moonreel://notify/toast`.

Settings of the player are the keys `playback.*` and `players.*` of
[09](09-settings.md#playback).
