# 5. Player

Decision [D6](17-decisions.md): Moonreel plays video in its own window by default, and
any play can go to an external player instead. Decision [D9](17-decisions.md): the
in-window player arrives one operating system at a time, so the external path must be
complete on its own.

Facts about mpv, IINA and libmpv in this document come from general knowledge of those
programs and from recent projects' write-ups, not from tests on Moonreel. The exception
is external mpv on Linux, which spike S4 tested on mpv 0.34.1 to 0.42.
The points that still need an experiment before code depends on them are listed in
[appendix B](appendix-b-open-spikes.md).

## Back ends

| ID | Kind | What Moonreel can do |
|---|---|---|
| `embedded` | libmpv inside the Moonreel window | Everything |
| `mpv` | External mpv, controlled over its JSON control socket | Everything except drawing its own controls over the video |
| `iina` | External IINA (macOS), same control socket | Same as `mpv` |
| `vlc` | External VLC, launch-only | Start; nothing is reported back |
| `syncplay` | Syncplay, launch-only | Start; nothing is reported back |
| `custom` | A user-defined command, launch-only | Start; nothing is reported back |

`player_list_backends()` returns each back end with `available`, `path`, `version` and,
when unavailable, a reason code (`not_installed`, `too_old`, `not_supported_on_os`,
`init_failed`), and with two flags: `control` (without it there is no seek, no next episode
and no range) and `used` (a play would use it now, by the rule below). It lists only the back
ends this build has, and `custom` only while a command is set. For `too_old`, `path` and
`version` name the copy that was found.

### Which back end a play uses

1. The back end named in the play request (the "Play with…" menu), if given.
2. Otherwise the setting `playback.default_backend`.
3. If that back end is unavailable or fails to start, fall back in this order:
   `embedded` → `mpv` → `iina` → `vlc`, each at most once. The first that starts is used, and
   a toast names it and the one that did not start; why is in the log. If none starts, the
   error `player.no_backend` offers [Open Tools], which leads to the player row of the Tools page.

Default value of `playback.default_backend`: `embedded` on a platform where the embedded
back end has shipped and passes its start-up check; otherwise `mpv` (`iina` on macOS when
IINA is installed and mpv is not).

## The interface

```rust
pub struct PlaybackRequest {
    pub show: WantedShow,                  // { anilist } or { local }, as the page knows it (03)
    pub title: String,                     // display title of the show
    pub episode: EpisodeNumber,
    pub mode: Mode,
    pub quality: QualityPref,
    pub start: StartAt,                    // Resume | Beginning | Seconds(f64)
    pub backend: Option<BackendId>,
    pub queue: Vec<EpisodeNumber>,         // range play: all its episodes, `episode` among them
}

pub enum PlayerCommand {
    Pause, Resume, TogglePause,
    SeekTo(f64), SeekBy(f64),
    SetVolume(u8), SetMuted(bool),
    SetSpeed(f64),
    SetSubtitlesVisible(bool), SetSubtitleDelay(f64), SetSubtitleScale(f64),
    SetAudioDelay(f64),
    SetQuality(QualityPref),
    SkipSegment,                           // jump to the end of the current skippable segment
    Next, Previous, Replay, PlayEpisode(EpisodeNumber),
    CancelAutoNext,
    AnswerWatched(bool),                   // to "was it watched?" after a launch-only player
    SetFullscreen(bool), SetMiniPlayer(bool),   // embedded only
    Stop,
}

pub struct PlayerSnapshot {
    pub session_id: u64,
    pub backend: BackendId,
    pub capabilities: Capabilities,        // what the UI may offer for this back end
    pub state: PlayerState,
    pub anilist_id: Option<AnilistId>,
    pub title: String,
    pub episode: EpisodeNumber,
    pub mode: Mode,
    pub is_local_file: bool,
    pub position: f64, pub duration: Option<f64>, pub buffered_until: Option<f64>,
    pub paused: bool, pub volume: u8, pub muted: bool, pub speed: f64,
    pub subtitles_available: bool, pub subtitles_visible: bool,
    pub quality: String, pub qualities: Vec<String>, pub quality_fallback: bool,
    pub quality_wanted: QualityPref,       // what the session asks for; More > Quality changes it
    pub start: StartAt,                    // what a Retry asks for: see Errors
    pub next_offer: Option<NextOffer>,     // the countdown while it runs, with the seconds left
    pub segments: Vec<SkipSegment>,        // { kind: Op | Ed | Recap | MixedOp | MixedEd, start, end }
    pub skip_offer: Option<SkipSegment>,   // the one that can be skipped at this moment
    pub has_next: bool, pub has_previous: bool,
    pub asks_if_watched: bool,             // only with `state: Ended`: see Launch-only back ends
    pub range: Option<EpisodeRange>,       // { first, last } while a range is being played
    pub error: Option<CommandError>,
}

pub enum PlayerState { Idle, Resolving, Loading, Playing, Paused, Buffering, Ended, Error }
```

No command raises the player's window, so the now-playing bar has no button for it yet
([02](02-screens-and-flows.md#external-playback)).

`Capabilities` is a set of flags (`control`, `position`, `seek`, `volume`, `speed`,
`subtitles`, `quality_switch`, `overlay_ui`, `mini_player`). Launch-only back ends have
none of them; the UI hides what a back end cannot do.

The request names no address: the engine looks the source ref up for each resolve
([04](04-engine-ani-cli.md)), and a downloaded episode is found by step 1 below. Before the
first session there is no snapshot. When a session ends, its last one stays, as `Idle` or
`Error`; `Stop` turns an `Error` into `Idle`. A command that means nothing in the present
state does nothing.

## A playback session, step by step

```
player_play(request)
  │
  ├─ 1. If the episode is downloaded in this version and the file exists → source = local file.
  │     The engine is asked for nothing. Skip to 4 (step 3 runs beside it all the same)
  ├─ 2. state = Resolving
  │     engine.source_ref(show, mode), then engine.resolve(source_ref, episode, mode)
  │     choose a link by the quality rule in 04
  ├─ 3. In parallel, without blocking playback:
  │     catalog.skip_segments(anilist_id, episode, duration)  (AniSkip, cached)
  ├─ 4. state = Loading
  │     start or reuse the back end; pass the stream and its headers
  │     the start position is given to the back end before the load
  ├─ 5. state = Playing / Paused / Buffering
  │     position saved every 5 s and on pause, seek, stop
  │     skip offers and auto-skip as segments are entered
  │     watched mark when the rule below is met
  └─ 6. End of file, Stop, or player closed
        persist final position; write a history event
        if auto-next applies → countdown → step 1 for the next episode
        else state = Idle
```

Only one session exists at a time. Starting a new one stops the current one first
(position saved). A session goes on through auto-next, Next, Previous and a chosen episode, and
keeps its ID; only another `player_play` starts a new one. It also keeps its back end, volume,
speed and quality preference. Volume is stored when it ends, speed only with
`playback.remember_speed`; a value beyond what the setting allows, set in the player's own
window, is stored as the nearest one. Neither is stored over a setting that was changed while
the session ran.

Once an episode is left, what the player still says about its file is ignored, the Next key
included, until the next file is loaded. What it says about itself (closed, volume, speed) counts.

A player that hangs holds up nothing for long. The user's commands that queued up behind one it
did not answer within 2 s are left out; what the session sends itself, such as dropping the
last episode's file, is still sent. Quitting Moonreel overtakes every queued command: the
position and the sitting are saved first, and only then is the player waited for.

A sitting begins with the first picture and ends with the episode or the session. Nothing is
recorded before it, so an episode that never loads does not touch a saved position. Each
sitting is one row in `history_events`, whose `seconds_watched` leaves out pauses and buffering.

The episode list for Next, Previous and auto-next is asked for once the first episode plays, so
that it does not hold up the picture. At the end of a stream the session waits for it if it has
not arrived.

### Downloaded episodes

- Whether an episode is downloaded is looked up for each one, when it starts. So a range, Next and
  auto-next go through files and streams as they come.
- The version is never switched unasked. When the dub is wanted, only the sub is downloaded and the
  source cannot be reached, the session ends with the engine's error, also at Next, auto-next
  and in a range. The page can offer the downloaded version, which is a new play with that `mode`.
- A file that is gone is marked as missing, and the session ends with `player.file_missing`. From
  then on the episode counts as not downloaded: the same play again streams it. A marked file that is
  back loses its mark and plays.
- Next and Previous need no connection. Until the engine has given its list, the last one stored for
  the show counts, however old; without one that has the episode, the downloaded episodes around this
  one between which no whole number is missing (after 2 comes 2.5 or 3, never 5). The end of a
  file never waits for the engine's list.
- `is_local_file` is true, `qualities` is empty, `quality` is that of the download, and
  `buffered_until` is null. `SetQuality` is only remembered for the next stream.
- A file that does not load, or ends before [its end](#when-a-stream-dies-mid-play), is not tried
  again: it would be the same file. The session ends with `player.file_failed`, and the position is
  kept.

### Resume, watched and next: the rules

| Rule | Value | Setting |
|---|---|---|
| Position is saved | Every 5 s while playing, and on pause, seek, stop, error | fixed |
| Resume is offered | When a saved position is over 30 s and under the watched threshold. The page decides (asking the user when the setting is `ask`) **before** it calls `player_play`, for every back end, and passes the answer as `start` ([02](02-screens-and-flows.md#resume-prompt)). The player module never prompts | `playback.resume` = `ask` (default), `always`, `never` |
| A start at or behind the end | Is the beginning. A saved position can be from a longer version than the file, one that was kept although it is too short above all. mpv 0.42 shows the last picture then and reports the end, and the episode would count as watched. The length of such a file is known before it plays; of any other the player tells it, and the episode is loaded once more | fixed |
| An episode becomes **watched** | At the first of: position ≥ 85 % of duration; position reaches the start of an outro segment that begins after 70 % of duration; the user presses Next after 50 % of duration; end of file, if it is [the real one](#when-a-stream-dies-mid-play) | `playback.watched_threshold` (50–95 %, default 85) |
| On watched | `watch_progress.watched = true`; the library entry follows by [the library rules](07-data-and-storage.md#rules-the-schema-cannot-express): progress rises if this is the next episode in order, and the status may change; a tracker update is queued ([08](08-metadata-and-trackers.md)) | |
| **Auto-next** | At end of file (or when the outro is skipped to the end) a 10-second countdown card offers the next episode; it starts unless cancelled | `playback.auto_next` (default on), `playback.auto_next_seconds` (0–30) |
| Next episode is | The next number in the engine's episode list for the same mode, not `n + 1` | fixed |
| Range play | See [Range play](#range-play) | |
| Previous | The previous number in the episode list | |
| After the last available episode | The card says when the next one airs if AniList knows | |

Within a session, Next, Previous and a chosen episode resume at a saved position that
qualifies, unless `playback.resume` is `never`: nobody can be asked at that point, and a start
from the beginning would overwrite the position. Auto-next and Replay start at the beginning.

A watched mark that could not be stored, or came before the show had its AniList ID, is tried
again whenever the position is saved. So is one that was forgotten while its episode is still
loaded, by clearing the history with what was watched or by taking the show off the watchlist
with "forget progress": the episode on screen keeps counting as watched. A forgotten mark that
is written again keeps a watchlist entry in step and never creates one.

Watched marks never go backwards through playback. Un-watching is a manual action on the
show page. The only automatic un-watching is a tracker pull that reports lower progress
([08](08-metadata-and-trackers.md#sync)).

### Range play

The request's `queue` holds the episodes of the range, in the order of the list, and the play
starts with one of them. At the end of each, the countdown of auto-next offers the one after it
in the queue, whatever `playback.auto_next` says; after the last one the session ends. Cancel
on the countdown and Stop end it as anywhere. Next, Previous and a chosen episode move as
anywhere: to an episode of the range and the range goes on from there, to one outside it and
the range is over. A change of version or quality keeps it. A failure leaves it in place, so
Retry goes on with it.

A range needs a player that says when a file has ended. The page offers range play only where
the player that a play would use now can be controlled ([02](02-screens-and-flows.md#show-page)).
Where the player turns out to be launch-only after all (Flatpak mpv without a socket), the
episode plays, the range ends with it, and one message (`player.range_ended`) says so.

### Quality change during playback

`SetQuality` picks from `qualities` in the session's link list if the links are less than
10 minutes old. Otherwise it resolves again while the episode plays on, with all its controls;
if that fails, a toast says why and the old stream stays. The back end loads the new URL at the
position reached by then, paused if it was paused. The session ID stays the same.

### When a stream dies mid-play

Stream links expire. If the back end reports a load or network error after playback
started, Moonreel resolves again once and reloads at the same position. A second failure before
two more minutes of the episode have played ends the session with `player.stream_failed`. A
stream that never loads is treated the same way and ends with `player.load_failed`. Only a
position that moves on by itself counts as playing: not the time that passed, not a load, not a
jump. A stream can load, show nothing and take minutes to fail, every time, and each round asks
the source again. Another quality does not change the count, another episode starts anew.

**A broken-off stream looks like a normal end.** mpv 0.35.1 and 0.42 report `end-file` with
reason `eof` and no error when a server answers 403 or 404 or drops the connection halfway,
for a plain file and for HLS alike ([S4](appendix-b-open-spikes.md#s4-mpv-control-socket)). So an
end of file counts as the end only when the last position is at most 5 % of the duration, and
never more than 10 seconds, short of it. Anything else, and any end of a file whose duration is
unknown, is a stream that died: it is resolved again and is not marked watched. Taking a real
end for a broken stream costs one more load; the other mistake would mark an episode watched
that was not. A stream that hangs without ending is shown as `Buffering` until mpv gives up.

## Arguments Moonreel passes

Moonreel builds the same arguments ani-cli 5.2.4 builds
([appendix A](appendix-a-ani-cli-reference.md#players-lines-403452-498509-534551)), so a
stream that plays in the terminal plays here.

For mpv-family back ends, as mpv option names (over the socket, set as properties before
`loadfile` except where the row says otherwise; in the embedded back end, as libmpv
options):

| Option | Value | When |
|---|---|---|
| `referrer` | `link.referer` | If present |
| `http-header-fields` | `Origin: <link.origin>` | If an origin is present |
| `demuxer-lavf-format` | `hls` | Only if `link.hls` and there is **no** subtitle URL (ani-cli's exact condition). Passed as an option of `loadfile`, **never** as a property |
| `audio-files` | `link.audio_url` | If present |
| `sub-files` | `link.subtitle_url` | If present |
| `force-media-title` | `<title> Episode <n>` (untranslated, as ani-cli does) | Always |
| `start` | Seconds, else `none` | Always |
| `resume-playback` | `no` | Always: otherwise a position saved by the user's mpv (watch later) wins over `start` |
| `sub-visibility`, `sub-scale` | From the settings, then as the session has them | Always |
| `volume`, `mute`, `speed`, `pause` | The same | Always |
| `user-agent` | Not set | ani-cli does not set one for the player |

List-valued options (`audio-files`, `sub-files`, `http-header-fields`) are set through
the list-typed property API (a JSON array over the socket; in the embedded back end each item is appended with mpv's `change-list` command, because `libmpv2` 7 has no node-array type), never
by joining with the separator character, so URLs containing `:` or `,` are safe.

The forced format also applies to the files in `audio-files`: under `hls`, a separate
audio URL loads only if it is itself an HLS playlist, and otherwise is dropped without an
error. ani-cli's arguments behave the same way. In 5.2.4 it always is one: the script takes
the audio URL only from an HLS master playlist
([S1](appendix-b-open-spikes.md#s1-bridge-loading)).

For downloaded files: the file path in the place of the URL, `sub-files` when there is a subtitle
file beside it, and `sub-auto` = `no`, as an option of `loadfile`. None of the options for a server is
set. Without `sub-auto=no`, mpv 0.42 with `fuzzy`, which the user's own configuration may
set, loaded the subtitles of episode 10 for episode 1.

## External mpv and IINA (`mpv`, `iina`)

### Starting

```
mpv <user's extra flags from settings>
    --idle=yes --force-window=immediate --keep-open=no
    --script-opts-append=autoload-disabled=yes [--autocreate-playlist=no] --no-terminal
    --input-ipc-server=<socket>
    [--config-dir is left alone: the user's mpv.conf and scripts apply]
```

- **mpv plays Moonreel's one file and never goes on to the next in its folder.** Which episode is
  next, and when, is for Moonreel to say. For a downloaded file the user's own mpv may see that
  differently, with the script `autoload.lua` or with `autocreate-playlist` in `mpv.conf`: on mpv
  0.42 the first played all other episodes of the folder after it, and with the second mpv also began
  with another entry than the one Moonreel follows. Both are switched off on the command line, for a
  launch-only mpv too. `autocreate-playlist` came with 0.39, and an older mpv does not start with an
  option it does not know, so only one that tells such a version is given it.

- The user's flags come first, because mpv takes the last value of an option: none of them can
  take away what Moonreel needs. An entry that is not an option (a file name, `--`, `--{`,
  `--}`) is left out with a warning in the log. An entry with one dash gets two: after
  `-vo` mpv would take the next argument as the value, after `--vo` it never does. When mpv ends
  at once with the user's flags, it is started once more without them, with a warning in the
  log. A changed path or flag starts another mpv for the next episode.
- Socket path: `$XDG_RUNTIME_DIR/moonreel/mpv-<pid>-<n>.sock` on Linux and BSD, or
  `<cache>/sockets/` without a runtime folder, as on macOS; `<pid>` is Moonreel's own and `<n>`
  counts the players it started. On Windows `\\.\pipe\moonreel-mpv-<pid>-<n>`; until that is
  built, the back end is `not_supported_on_os` there.
- Whoever can open the socket can make mpv run programs. So the folder has mode 0700, and mpv
  is not started when the folder is a link, not a folder, or another user's.
- IINA: `iina-cli --no-stdin --keep-running --mpv-input-ipc-server=<socket>`
  plus the same options with the `--mpv-` prefix. IINA is started fresh for each session
  because options are only accepted at launch.
- Flatpak mpv on Linux (`flatpak run io.mpv.Mpv`) is a launch path of the `mpv` back end
  ([S5](appendix-b-open-spikes.md#s5-flatpak-mpv-and-iina)). The sandbox reaches the socket's
  folder because it is passed by its full path, `--filesystem=<folder>`, and exists before the
  start. It is started with `--force-window=no`, so that there is no window until a file is
  loaded. If the socket does not appear within 5 s, that mpv is ended and the back end is
  launch-only for the session: `flatpak run io.mpv.Mpv` with the file, its headers and its
  start position on the command line. Its own configuration is in
  `~/.var/app/io.mpv.Mpv/config/mpv`, not in `~/.config/mpv`. Stopping it ends its whole
  process group: ending `flatpak run` alone leaves the sandbox running.
- Moonreel waits up to 5 s for the socket, then connects. The mpv process is reused
  between episodes of one sitting and quits when Moonreel quits or after 10 minutes idle.
- After `Stop` or the last episode the window goes and the process stays:
  `force-window` is set to `no`, then `stop` is sent. mpv 0.35 keeps the window when nothing
  was playing any more. `force-window` is written again until the window is gone, because
  `reset-on-next-file` undoes it at the end of the file. An mpv that has not done all of this within 700 ms is told to quit, and
  killed after another second: together less than the 2 s a session waits for a stop. When
  nobody waits for the stop any more, mpv is killed at once.
- A crash of Moonreel, or killing it, leaves mpv running: nothing is there to stop it.
- Closing Moonreel's window during a session does not quit Moonreel: the window hides and
  the process stays until the session ends, so tracking continues
  ([02](02-screens-and-flows.md#window-and-os-behaviour)).
- What the app shows for an external session (starting, playing, error, the remote
  popover): [02](02-screens-and-flows.md#external-playback).

### Protocol

mpv's JSON IPC: one JSON object per line in each direction.

- Requests carry a `request_id`; replies echo it with `error: "success"` or an error
  string.
- At connect: `observe_property` for `time-pos`, `duration`, `pause`, `volume`, `mute`,
  `speed`, `paused-for-cache`, `demuxer-cache-time`, `sub-visibility`. `time-pos` updates are throttled to one per second before they reach the
  frontend.
- Loading an episode: set the per-file options as properties, send `loadfile`, then wait
  for the `file-loaded` event. Resuming uses `start`, not a seek after loading.
- **Properties carry over to the next file**, so every per-file property is written before
  every load. A file with no value of its own gets the one mpv reported at connect (the
  user's `mpv.conf` applies), except: `start` is `none`, `pause` is `false`, and `aid` and
  `sid` are `auto`. Speed and volume are meant to carry over.
- With `reset-on-next-file` in the user's `mpv.conf`, mpv undoes at the end of a file what was
  written while it played, and `loadfile` ends the old file after the properties are written. So
  when that option is set, Moonreel first sends `stop` and waits until `path` has no value.
  `idle-active` does not do: it turns true with the `stop`, before mpv has undone anything.
- **Never write `demuxer-lavf-format` as a property, not even to `""`.** On mpv 0.34 to
  0.37 an empty string does not unset it: once anything has written the property, a later
  forced load leaves it broken and every load after that fails with "Unknown lavf
  format". Passed only as an option of `loadfile`, mpv restores it itself. Use named arguments, because
  the positions of `loadfile`'s arguments changed in mpv 0.38:
  `{"command": {"name": "loadfile", "url": "<url>", "flags": "replace", "options": {"demuxer-lavf-format": "hls"}}}`.
  The embedded back end must not leave it set either.
- Commands map directly: `["set_property", "pause", true]`, `["seek", 734.2, "absolute"]`,
  `["set_property", "volume", 80]`, and so on.
- Events used: `file-loaded`, `end-file` (with `reason`: `eof`, `stop`, `quit`, `error`
  and, for errors, `file_error`), `seek`, `playback-restart`, `client-message`. A
  `loadfile` over a playing file first sends `end-file` with reason `stop` for the old one,
  which is not the user stopping. Events of the old file can still arrive after the answer to
  `loadfile`, so they are told apart by the `playlist_entry_id` in that answer.
- The user closing mpv's window ends the session normally (position is already saved). The
  socket closes with it: `player.ipc_lost` is reported only when mpv still runs a second later.
- A title, address or header from the source is always one JSON value, of a property or of
  `loadfile`. Over the socket mpv expands no `${…}` in it and never reads it as a command.

### Skipping and next inside mpv's own window

Moonreel owns no pixels in mpv's window, so it uses mpv's own facilities, with no Lua
script installed:

- On entering a skippable segment: `["show-text", "<translated: Press Tab to skip intro>", 5000]`.
  When the offer ends before the text does, the text is taken away, also when that is
  because the episode, the quality or the stream changes.
- At session start, `["keybind", "Shift+n", "script-message moonreel next"]`, and the same for
  `skip`. mpv delivers the keys to Moonreel as `client-message` events with `args`
  `["moonreel", "next"]`.
- Automatic skipping: when `time-pos` enters a segment and the matching auto-skip setting
  is on, `["seek", <segment end>, "absolute"]`. mpv's `seek` event arrives before the new
  position, which is how a jump is told apart from playing into a segment.
- Auto-next countdown: `show-text` every second with the translated
  `host.mpv.next_countdown` ([14](14-i18n-and-accessibility.md#strings-used-outside-the-page)).
  For the length of the countdown only, `players.mpv_key_cancel_next` (default `ESC`) is bound
  to `script-message moonreel cancel-next`.
- Segments are also written as chapters (`chapter-list` property) so they show on mpv's
  seek bar, with their translated names, and a chapter without a name where no other segment
  begins at the end of one. mpv starts each file without them.

The skip hint names the key that is bound, also where the setting has been changed since;
where mpv refused the name there is no hint.

The three key bindings are configurable in settings ([09](09-settings.md#players)). Nothing
removes what `keybind` binds. So the command the key had before is read from the property
`input-bindings` and bound to it again: for the countdown's key when the countdown ends, for
the others when the session ends. A key that did nothing gets `ignore`. Input sections
(`define-section`) would undo themselves, but mpv's manual calls them deprecated outside mpv
itself.

## In-window back end (`embedded`)

libmpv runs inside the Moonreel process (Rust crate `libmpv2`, with its render-API
support). The WebView is made transparent where the video should show, and Moonreel's
React player controls are drawn above it.

```
┌──────────────── Moonreel window ────────────────┐
│  WebView (transparent in the player region)     │   React: controls, episode drawer,
│  ─────────────────────────────────────────────  │   skip button, next-episode card
│  native video surface, drawn by libmpv          │
└──────────────────────────────────────────────────┘
```

libmpv options for every platform: `vo=libmpv` (or `gpu`/`gpu-next` where a window handle
is used), `hwdec=auto-safe`, `config=no` unless `playback.embedded_load_mpv_conf` is on
([G19](17-decisions.md)), `osc=no`, `input-default-bindings=no`,
`input-vo-keyboard=no`, `cursor-autohide=no`, `keep-open=yes`, `idle=yes`,
`ytdl=no`, `sub-auto=no` for local files, `audio-client-name=Moonreel`.

### Per platform

| OS | Surface | Status (from research) | Phase |
|---|---|---|---|
| Windows | A child window below WebView2; libmpv gets its handle through the `wid` option; WebView2's background is transparent | Proven by an existing Tauri plugin that calls Windows "fully tested" | 6a |
| Linux (X11 and Wayland) | Re-parent the Tauri window's content into a `GtkOverlay`: a `GtkGLArea` at the bottom, the WebKitGTK view on top with a transparent background. libmpv draws into the GL area's framebuffer through the OpenGL render API on GTK's `render` signal; libmpv's update callback queues a redraw | Built by several projects in late 2026, with reported problems (below) | 6b |
| macOS | A layer-backed `NSView` under the `WKWebView` (which has `drawsBackground = false`); libmpv draws through the OpenGL render API into a `CAOpenGLLayer` | No working Tauri example found; highest risk | 6c |

Reported Linux problems to design around (each is a spike item):

- With a transparent WebKitGTK layer the video was sometimes invisible; one project fell
  back to native GTK controls. Mitigation to test: make only the player route
  transparent, and turn WebKit's accelerated compositing mode to the value that works.
- Redrawing only the GL area gave black frames on X11; the whole overlay had to be queued
  for drawing.
- Under an EGL/GLES context the GL symbol lookup callback needed explicit loading of
  `libGLESv2`, `libGL` and `libEGL`.
- `LC_NUMERIC` must be reset to `C` after GTK initialises, or libmpv refuses to start.
- libmpv's update callback must be throttled into the GTK main loop (one pending redraw
  at most).

Start-up check: at app start the embedded back end creates a libmpv handle and a render
context without loading a file. If that fails, `embedded` is reported unavailable with
`init_failed` and the next back end is used. A setting
`playback.embedded_disabled_reason` remembers a crash during the previous session's
embedded start, so a broken driver does not cause a crash loop.

Where libmpv comes from: bundled with the app on Windows and macOS and in the AppImage;
the system library (`libmpv.so.2`, from the `mpv` package) for deb, rpm and AUR builds.
See [11](11-platforms-and-packaging.md).

### Player UI

Sketches are in [02-screens-and-flows.md](02-screens-and-flows.md#player). The controls
are React components drawn over the video:

- Top bar: back, show title and episode, "Play with…" menu.
- Bottom bar: play/pause, previous, next, seek bar with buffered range and segment marks,
  time, volume, subtitles, quality, speed, episode drawer, mini-player, fullscreen.
- Skip button (bottom right) while inside a segment; next-episode card at the end.
- Controls hide after 3 s without input while playing; any input shows them.
- **Mini player:** leaving the player route while playing shrinks the video to a
  320×180 corner tile with play/pause, close and "expand". The video surface is resized,
  not recreated.
- **Fullscreen:** the Moonreel window goes fullscreen and the shell chrome hides.

Because the page above the video is transparent, the player route must not paint an
opaque background, and no CSS `backdrop-filter` may sit over the video region (it forces
an opaque intermediate surface on some platforms).

### Things mpv normally does that the host must do

| Need | How |
|---|---|
| Keep the screen awake while playing | Linux: `org.freedesktop.ScreenSaver.Inhibit` over D-Bus, falling back to the portal; Windows: `SetThreadExecutionState`; macOS: an IOKit power assertion. Released on pause after 2 minutes and on stop. Downloads hold off suspend only ([06](06-downloads.md#keeping-the-computer-awake)). |
| Keyboard shortcuts | Handled in the WebView ([14](14-i18n-and-accessibility.md#keyboard-shortcuts)); libmpv's own bindings are off. |
| Subtitle styling | libmpv options `sub-scale`, `sub-color`, `sub-border-size` from settings. |
| Screenshots | Not in 1.0. |

## Launch-only back ends (`vlc`, `syncplay`, `custom`)

Commands (from [appendix A](appendix-a-ani-cli-reference.md#players-lines-403452-498509-534551)):

```
vlc --no-one-instance --play-and-exit --http-referrer=<referer>
    --meta-title="<title> Episode <n>" [--start-time=<seconds>] <url>
    ":input-slave=<subtitle url>#<audio url>"

syncplay <url> -- --referrer=<referer> [--http-header-fields=Origin: <origin>]
    [--demuxer-lavf-format=hls] [--audio-file=<audio url>] [--sub-file=<subtitle url>]
    --force-media-title="<title> Episode <n>" [--start=<seconds>]
```

`--no-one-instance` keeps VLC from handing the file to a window that is already open and
returning at once, which would look like an episode closed right away. VLC on macOS does not
have the option, so it is left out there.

Syncplay's executable: `syncplay` on Linux and BSD,
`/Applications/Syncplay.app/Contents/MacOS/syncplay` on macOS,
`C:\Program Files (x86)\Syncplay\Syncplay.exe` on Windows, or the path in settings.
Syncplay shows its own room dialog; Moonreel does not configure rooms.

**Custom command.** A template stored as an argument list, with placeholders replaced per
argument (never through a shell): `{url}`, `{referer}`, `{origin}`, `{audio}`,
`{subtitle}`, `{title}` (of the show), `{episode}`. Example for Chromecast: `catt`, `cast`,
`{url}`. The first entry is the program and is taken as it stands. A value fills the argument
its placeholder stands in and no more, whatever it holds: nothing is split, quoted or filled
in a second time. An argument that consists only of an empty placeholder is dropped. There is
no placeholder for the start position, so the page does not ask where to resume before a play
with this player. For a downloaded episode `{url}` is the path of the file, `{subtitle}` that of
the subtitle file beside it, and `{referer}`, `{origin}` and `{audio}` are empty.

**Downloaded files.** VLC gets `--no-sub-autodetect-file` and the subtitle file as
`--sub-file=<path>`: it splits an `:input-slave` at `#`, and by itself it loaded the subtitles of
episode 10 for episode 1, even before the file it was given (measured with VLC 3). Syncplay passes
`--sub-auto=no` and `--sub-file=<path>` on to its player; that is not tried.

Launch-only players are started detached, outside the process group Moonreel kills on
exit, so quitting Moonreel leaves them running. Stop, and a play that starts while one runs,
close the player Moonreel started: its process group is asked to end, and after 2 s killed.
No other window of the same program is touched.

A program that ends within 2 s with an error code, or by a signal, did not start, and the
play fails with that error (`player.backend_start_failed`, with the fallback above). One that
ends at once without an error counts as a viewing that was closed at once.

Since nothing is reported back ([G18](17-decisions.md)):

- The session state is `Playing` while the process runs. No position is known.
- When the process ends, or on Stop: if it ran for at least 70 % of the episode's length
  (AniSkip's episode length, else AniList's `duration`, else 24 minutes), the episode is marked
  watched and the session is over (`Idle`).
- Otherwise the state is `Ended` with `asks_if_watched`, and the now-playing bar asks "Mark
  Episode N as watched?" with Yes and No for 30 s; no answer means no. Yes marks it by the same
  rule as any watched episode. (`Ended` without `asks_if_watched` is the end of a file in a
  controlled player.) For a show that AniList does not know yet nothing can be marked, and
  nothing is asked.
- If Moonreel quits, or another play starts, while the player is still running, the 70 % rule
  is applied to the time elapsed so far and nothing is asked.
- The time is measured by a clock that neither a change of the system's time nor, on Linux, a
  suspended computer moves.
- No resume position is stored, and a saved one stays. No auto-next: the show page simply
  highlights the next episode.

## Skip segments (AniSkip)

Source and caching: [08](08-metadata-and-trackers.md#aniskip). The player receives
`segments` shortly after playback starts (they are fetched in parallel and may arrive
late or never, and playing does not wait for them). It asks once when the episode is opened
and once more with the file's duration; an empty second answer leaves the first in place.
An answer for an episode that the session has left is dropped.

| Kind | Button label key | Auto-skip setting (default) |
|---|---|---|
| `Op`, `MixedOp` | `player.skip.intro` | `playback.auto_skip_intro` (off) |
| `Ed`, `MixedEd` | `player.skip.outro` | `playback.auto_skip_outro` (off) |
| `Recap` | `player.skip.recap` | `playback.auto_skip_recap` (off) |

- A segment is offered from its start until 1 s before its end, while the episode plays or
  is paused, by a session with `control`. Skipping seeks to its end.
  Where segments overlap, the one that starts first is offered.
- Nothing is offered or marked before the file's duration is known: whether the times are of
  this cut cannot be told then.
- A segment shorter than 5 s, or one that starts beyond the file's duration, is ignored.
- If the file's duration differs from AniSkip's `episodeLength` by more than 5 s, shift
  every segment by the difference only when it is under 30 s; otherwise ignore the
  segments (they belong to a different cut).
- Skipping an outro that ends within 5 s of the end of the file counts as end of file: the
  player drops the file, and the rule for its end applies.
- Automatic skipping takes each kind once for each episode of a session, and never while
  paused. It looks at every segment that holds the position, not only at the offered one,
  and a jump that is under way is not cut short by one to an earlier place.
  A jump of the user's into a segment only offers it, also
  when the times arrive after the jump: what holds the place where the last jump ended is
  not skipped by itself. And a segment that was skipped
  by hand is not skipped again by itself, so going back to watch one is always possible.

## OS media controls

The `souvlaki` crate, used by `crates/player`, publishes now-playing metadata (show title,
"Episode N" from `host.media.episode`, the poster's file in the image cache, duration,
position, and on Linux the volume) and handles play, pause, next, previous, stop, seek and
volume from the OS: MPRIS on Linux, the system media transport controls on Windows, Now
Playing on macOS. Requests to raise or to quit the app are ignored. Only sessions with the
`control` capability publish, and the entry goes when the session ends, after the system has
been told that playback has stopped and been given empty metadata: macOS keeps what it was
told last. An update that the system refuses is logged once, and later ones are still sent.
Metadata that is refused with a poster is sent again without it.

Without a session bus, or without a window on Windows, playback goes on without them and one
line is logged. Both are checked before `souvlaki` is started, which panics otherwise. The
bus name ends in the process number, because a name that is taken panics too. Windows and
macOS are unproven.

## Errors

| Code | Cause | What the user sees |
|---|---|---|
| `player.no_backend` | Nothing playable is installed, or mpv does not start | [Open Tools], to the player row of the Tools page; "Play with…" where another player is there |
| `player.backend_start_failed` | Process would not start, or socket never appeared | Toast with the back end name; falls back to the next one |
| `player.embedded_init_failed` | libmpv or the surface failed | One-time explanation; default switches to external for this session |
| `player.load_failed` | mpv reported an error loading the URL | Tries one re-resolve, then shows Retry and "Play with…" |
| `player.stream_failed` | Network error mid-play, twice | Position is kept; Retry and "Play with…" |
| `player.file_missing` | Downloaded file was moved or deleted | Offers to stream instead and marks the file missing |
| `player.file_failed` | Downloaded file does not load, or ends before its end | Position is kept; "Play with…" |
| `player.ipc_lost` | Control socket closed while mpv still runs | Session continues as launch-only; controls grey out |

Retry, and the offer of the other version, send the `start` of the snapshot: the one that was
asked for while no link was there to apply it to, and the position reached after that. So a
declined "Resume" stays declined, and a stream that dies past the watched threshold goes on
where it was. `player.no_backend` says what is wrong with mpv in the param `reason`
(`not_installed`, `flatpak_missing`, `too_old`, `not_supported`, `not_started`); the command
that installs it comes with `not_installed` alone. `flatpak_missing` is the state where
`players.mpv_flatpak` is on and the Flatpak is not there: no other mpv is looked for then, so a
package would change nothing, and [Open Tools] leads to the Flatpak command and the switch.

Engine errors during `Resolving` are passed through unchanged
([04](04-engine-ani-cli.md#mapping-upstream-messages)).
