# 6. Downloads

Decision [D10](17-decisions.md): a full download manager, without unattended
auto-download. Decision [G2](17-decisions.md): Moonreel runs yt-dlp and ffmpeg itself,
with links from the engine and the same arguments ani-cli uses, because `ani-cli -d` has
no queue, pause or progress output.

## Jobs

One job is one episode.

```rust
pub struct DownloadJob {
    pub id: i64,
    pub anilist_id: AnilistId,
    pub title: String,                 // show title at enqueue time, used for naming
    pub episode: EpisodeNumber,
    pub mode: Mode,
    pub quality: QualityPref,
    pub subtitles: SubtitleHandling,   // Embed | Sidecar | None
    pub state: JobState,
    pub tool: Option<Tool>,            // YtDlp | Ffmpeg, decided at start
    pub received_bytes: u64,
    pub total_bytes: Option<u64>,      // often unknown for HLS
    pub fragments_done: Option<u32>, pub fragments_total: Option<u32>,
    pub speed_bps: Option<u64>, pub eta_seconds: Option<u64>,
    pub quality_actual: Option<String>,
    pub attempts: u32,
    pub error: Option<CommandError>,
    pub target_path: PathBuf,          // final file, decided at enqueue from the template
    pub order: i64,                    // queue position
}
```

### States

```
              ┌──────────┐  slot free   ┌───────────┐  links ok  ┌─────────────┐
 enqueue ───► │  Queued  │ ───────────► │ Resolving │ ─────────► │ Downloading │
              └──────────┘              └───────────┘            └──────┬──────┘
                 ▲   ▲  resume               │ engine error             │ tool exits 0
                 │   │                       ▼                          ▼
                 │  ┌────────┐  pause   ┌─────────┐              ┌──────────────┐
                 │  │ Paused │ ◄─────── │ (any    │              │ Finishing    │ subtitles,
                 │  └────────┘          │ active) │              │              │ move into place
                 │ retry                └─────────┘              └──────┬───────┘
              ┌──────────┐  failure after retries                       ▼
              │  Failed  │ ◄────────────────────────────────────  ┌───────────┐
              └──────────┘                                        │ Completed │
              ┌───────────┐  cancel (from any state but Completed)└───────────┘
              │ Cancelled │
              └───────────┘
```

| State | Meaning | Persisted | On app start |
|---|---|---|---|
| `Queued` | Waiting for a slot | yes | stays |
| `Resolving` | Asking the engine for links | yes | → `Queued` |
| `Downloading` | A tool process is running | yes | → `Queued` (part files are kept) |
| `Finishing` | Subtitles, mux, move | yes | → `Queued`; the finishing step is repeatable |
| `Paused` | Stopped by the user or by a queue-wide pause | yes | stays |
| `Failed` | Gave up; `error` says why | yes | stays |
| `Completed` | File is in place and indexed | yes | stays; the row leaves the queue view after the session, the file stays in the library |
| `Cancelled` | Removed by the user; part files deleted | no | row is deleted |

### The queue

- Jobs start in `order`. `downloads.parallel` (default 2, range 1–4) are active at once.
- Resolves are limited by the engine to two at once, started at least a second apart
  ([04](04-engine-ani-cli.md#timeouts-and-limits)), so a batch of 24 episodes trickles through; it does not hit the site with 24 searches.
- Queue-wide pause and resume exist ("Pause all"). Reorder is drag and drop or
  "move to top".
- A job is a duplicate if a non-cancelled job or an indexed file exists for the same
  show, episode and mode. Enqueuing a duplicate is refused per item with
  `downloads.duplicate`; a batch reports how many were skipped.

## Running a job

### 1. Before starting

- **Tools:** yt-dlp and ffmpeg must be known to `tools`. Missing ffmpeg is fatal for the
  job (`downloads.tool_missing`); missing yt-dlp only removes the preferred path.
- **Disk space:** free space on the target volume must be at least
  `downloads.min_free_space` (default 2 GB) plus an estimate for this job (height-based:
  360p 120 MB, 480p 180 MB, 720p 320 MB, 1080p 600 MB per 24 minutes, scaled by AniList's
  episode duration). If not, the whole queue pauses with `downloads.disk_full`.
- **Folder:** create the show folder. If the final file already exists and is not in the
  index, do not overwrite: fail with `downloads.file_exists` and offer "Add to library" or
  "Replace".

### 2. Resolve

`engine.resolve` for the job's show, episode and mode, then the quality rule from
[04](04-engine-ani-cli.md#choosing-a-link). Record `quality_actual`. Links are never
stored; every start and every resume resolves again.

If the engine says `engine.no_sources` for dub, the job fails with that code; Moonreel
does not silently download the sub version.

### 3. Choose the tool

Same rule as ani-cli 5.2.4: **yt-dlp** when the link has no separate audio URL and yt-dlp
is available; otherwise **ffmpeg**.

### 4. Download

Part files live in `downloads.temp_dir` (default: a `.moonreel-tmp` folder inside the
download folder, so the final move is a rename on the same volume) under
`<job id>/`.

**yt-dlp**

```
yt-dlp --ffmpeg-location <ffmpeg path>
       --referer <referer>
       [--add-header "Origin: <origin>"]
       --no-skip-unavailable-fragments
       --fragment-retries 10
       -N <downloads.fragments>
       -P <temp>/<job id> -P temp:<temp>/<job id>
       -o "video.mp4"
       --newline --no-colors --no-playlist
       --progress-template "download:MRDL|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(progress.fragment_index)s|%(progress.fragment_count)s"
       [--limit-rate <downloads.speed_limit>]
       <url>
```

Differences from ani-cli, each deliberate:

| ani-cli | Moonreel | Why |
|---|---|---|
| `--fragment-retries infinite` | `10` | An expired link would otherwise hang the job forever; Moonreel re-resolves and retries instead |
| `-N 16` | `downloads.fragments`, default 8 | Two jobs run at once by default, so 8 each opens the same 16 connections one ani-cli download does. A setting, so a user can be gentler or faster |
| `-P <download dir>` and name from the title | Job folder and a fixed name | The final name is applied in step 6, after sanitising |
| (no progress output) | `--newline` and a progress template | Machine-readable progress |

**Resume is a requirement, not yet a verified fact.** Running the same command again with
the same output folder must continue from the fragments already on disk. yt-dlp keeps
fragment state beside its part file and continues by default, but whether that holds
after the stream URL has changed (links expire, so a resume always has a fresh URL) must
be confirmed in spike S6 ([appendix B](appendix-b-open-spikes.md)). If it does not hold,
yt-dlp jobs behave like ffmpeg jobs: pause means start over, and the UI says so.

Progress lines start with `MRDL|`; fields may be `NA`. Other output is logged at debug
level. Exit code 0 means success.

**ffmpeg**

```
ffmpeg -nostdin -hide_banner -loglevel error -progress pipe:1 -nostats
       [-extension_picky 0]
       -referer <referer> -headers "Origin: <origin>\r\n"
       -i <url>
       [[-extension_picky 0] -referer <referer> -headers "Origin: <origin>\r\n" -i <audio url>]
       -c copy
       -y <temp>/<job id>/video.mp4
```

- `-extension_picky 0` is added only for HLS links and only when
  `ffmpeg -hide_banner -h demuxer=hls` lists `extension_picky` (checked once per ffmpeg
  binary and cached). This is ani-cli's rule.
- `-headers` is omitted when there is no origin.
- `-progress pipe:1` prints `key=value` blocks (`out_time_us`, `total_size`, `speed`,
  `progress=continue|end`). Percentage is `out_time` divided by the expected duration
  (AniSkip's episode length, else AniList's `duration`); when no duration is known the UI
  shows bytes and elapsed time without a percentage.
- **ffmpeg cannot resume.** Pausing an ffmpeg job stops it; resuming starts again from
  zero. The UI says so on the pause button's tooltip for such jobs
  (`downloads.pause_restarts`).

### 5. Pause, resume, cancel, retry

| Action | yt-dlp job | ffmpeg job |
|---|---|---|
| Pause | Terminate the process group; keep the job folder | Terminate; delete the partial file |
| Resume | Resolve again; run the same command in the same folder | Resolve again; start over |
| Cancel | Terminate; delete the job folder | Same |
| App quits | As pause, but state returns to `Queued` on next start | Same |

Termination: SIGTERM to the process group, SIGKILL after 5 s (Unix); terminate the job
object (Windows).

**Automatic retries.** A job that fails in `Resolving` or `Downloading` is retried up to
`downloads.retries` times (default 3) with waits of 30 s, 2 min and 10 min, resolving
again each time. It is not retried for: `engine.no_sources`, `engine.episode_not_released`,
`downloads.disk_full`, `downloads.tool_missing`, `downloads.file_exists`,
`downloads.permission_denied`. If three
different jobs fail in a row with engine errors, the queue pauses. The queue does not
raise the engine banner itself: those failures are engine operations like any other and
count towards the health rule in [04](04-engine-ani-cli.md#health), which alone decides
the banner.

### 6. Finish

1. **Subtitles**, if the chosen link has a subtitle URL and handling is not `None`:
   fetch it with the engine's curl binary, with the script's user agent (reported by the
   engine, [04](04-engine-ani-cli.md#output-protocol-bridge-protocol-1); omitted if
   unknown), the link's referer and origin, and a 20-second limit, to `<job folder>/subs.vtt`. A failed fetch is not fatal; the job
   completes, its file is indexed with `subtitles = 'none'`
   ([07](07-data-and-storage.md#schema-version-1)), and the row shows a warning badge ("Subtitles
   could not be fetched").
   - `Embed` (default): ani-cli's command,
     `ffmpeg -y -loglevel error -i video.mp4 -i subs.vtt -map 0 -map -0:s -map 1 -c copy -c:s mov_text subbed.mp4`,
     then replace `video.mp4`. If muxing fails, fall back to `Sidecar`.
   - `Sidecar`: keep the file as `<final name>.en.vtt` next to the video.
2. **Verify:** the output exists and is larger than 1 MB; `ffprobe` (if present) reports a
   video stream and a duration within 10 % of the expected one when that is known. A
   failed check fails the job with `downloads.output_invalid` and keeps the file in the
   job folder for inspection.
3. **Move** `video.mp4` (and the sidecar) to `target_path`; delete the job folder.
4. **Index** the file ([07](07-data-and-storage.md)) and emit `moonreel://library/changed`.
5. **Notify** if `notifications.download_finished` is on: one OS notification per
   finished batch, not per episode.

## Naming

`downloads.folder` default: the OS videos folder plus `Moonreel` (`XDG_VIDEOS_DIR`,
`%USERPROFILE%\Videos`, `~/Movies`).

`downloads.template` default: `{title}/{title} Episode {episode}.mp4`. This matches
ani-cli's file name (`<title> Episode <n>.mp4`) inside a per-show folder.

| Token | Value |
|---|---|
| `{title}` | The display title in the user's title-language setting |
| `{title_romaji}`, `{title_english}` | Specific titles, falling back to `{title}` |
| `{episode}` | Episode number as text (`7`, `12.5`) |
| `{episode:02}`, `{episode:03}` | Integer part zero-padded; a fractional part is kept (`07`, `12.5`) |
| `{mode}` | `sub` or `dub` |
| `{quality}` | Actual quality (`1080p`) |
| `{year}` | Start year from AniList, or empty |
| `{anilist_id}` | The ID |

Rules:

- The template must end in `.mp4` and contain `{episode}` in some form; the settings
  field validates this and shows a live example.
- Each path segment is sanitised after substitution: replace `<>:"/\|?*` and control
  characters with `_` (ani-cli's set), trim trailing dots and spaces, replace Windows
  reserved names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`9`, `LPT1`–`9`) by appending `_`,
  collapse runs of whitespace, and cut the segment to 120 UTF-8 bytes without splitting a
  character. An empty segment becomes `_`.
- The same sanitiser runs on every OS so a library moves between systems unchanged.
- `target_path` is fixed at enqueue. Changing the template later affects new jobs only.

## The offline library

Every completed job adds a row to `download_files` (show, episode, mode, path, size,
quality, subtitle state, added time).

- **Show page:** downloaded episodes carry a badge; playing one uses the local file
  ([05](05-player.md#a-playback-session-step-by-step)). If both a sub and a dub file
  exist, the play mode decides.
- **Downloads screen → Library tab:** files grouped by show, with size, play, reveal in
  file manager, delete.
- **Rescan** (`downloads_rescan`, also at startup, at most once a day unless asked): for
  each indexed row check the file exists. Missing files are marked `missing`, not
  removed, so a detached drive does not wipe the index; a "Clean up missing" action
  removes them.
- **Delete** moves the file to the OS trash where the platform supports it, otherwise
  deletes it, after a confirmation.
- Files the user drops into the folder by hand are not imported in 1.0.

## Enqueueing from the UI

The "Download" dialog on a show page ([02](02-screens-and-flows.md#download-dialog)):

| Choice | Options |
|---|---|
| Episodes | This episode; selection; range (from–to); all; all unwatched |
| Version | Sub or dub (default from `playback.mode`) |
| Quality | Best; 1080p; 720p; 480p; 360p; worst (default from `downloads.quality`) |
| Subtitles | Embed; separate file; none |

A batch larger than 50 episodes asks for confirmation and states the estimated size.

## Closing the window with downloads running

Setting `downloads.on_close`: `ask` (default), `continue`, `pause`.

- `continue`: the window hides, a tray icon appears with progress, "Open Moonreel",
  "Pause all" and "Quit". When the queue empties the app quits if the window is still
  hidden ([G16](17-decisions.md)).
- `pause`: jobs go to `Queued` and the app quits; they continue on next launch.

The computer is kept from sleeping while a job is active (`downloads.prevent_sleep`,
default on), using the same OS mechanisms as the player.

## Errors

| Code | Cause | Retried automatically |
|---|---|---|
| `downloads.tool_missing` (param `tool`) | ffmpeg not found, or neither tool found | no |
| `downloads.disk_full` | Below the free-space floor, or a write failed with "no space" | no; queue pauses |
| `downloads.file_exists` | Target path occupied by an unknown file | no |
| `downloads.duplicate` | Already queued or downloaded | no |
| `downloads.tool_failed` (params `tool`, `exit_code`) | Tool exited non-zero | yes |
| `downloads.stalled` | No progress for 120 s | yes (process is killed first) |
| `downloads.output_invalid` | Verification failed | yes, once |
| `downloads.permission_denied` | Cannot write to the folder | no |
| `downloads.pause_restarts` | Informational | |
| any `engine.*` | From resolve | per the list above |
