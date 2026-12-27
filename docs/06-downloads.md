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
    pub retry_at: Option<i64>,         // a job in the queue that has to wait first
    pub downloaded: bool,              // the video in the job folder is whole; only the finish is left
    pub temp_dir: PathBuf,             // decided at enqueue; the job folder is inside it
    pub target_path: PathBuf,          // final file, fixed at enqueue but for {quality}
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
| `Queued` | Waiting for a slot, or after a failure for the time of the next try | yes | stays; the wait goes on, for at most 10 min |
| `Resolving` | Asking the engine for links | yes | → `Queued` |
| `Downloading` | A tool process is running | yes | → `Queued` (part files are kept) |
| `Finishing` | Subtitles, mux, move | yes | → `Queued`, and from there straight back to `Finishing` if the video is still in the job folder; the finishing step is repeatable |
| `Paused` | Stopped by the user, this job alone. A queue-wide pause puts jobs back to `Queued` | yes | stays |
| `Failed` | Gave up; `error` says why | yes | stays |
| `Completed` | File is in place and indexed | yes | stays; the row leaves the queue view after the session, the file stays in the library |
| `Cancelled` | Removed by the user. The row stays until the tool has ended and the files are deleted | until then | files and row are deleted |

### The queue

- Jobs start in `order`. `downloads.parallel` (default 2, range 1–4) are active at once.
- Resolves are limited by the engine to two at once, started at least a second apart
  ([04](04-engine-ani-cli.md#timeouts-and-limits)), so a batch of 24 episodes trickles through; it does not hit the site with 24 searches.
- One task owns the queue and is the only one to write the state of a job. Commands, what a
  tool says and its end reach it one after the other. A command that means nothing in the
  state a job is in, that comes twice, or that is for a job that is gone changes nothing.
- A job whose tool is still ending keeps its slot, so a quick pause and resume never has two
  tools in one folder. A download that ends well in the moment of a pause is kept: the job
  stays `Paused` and goes on from the finish.
- Queue-wide pause and resume exist ("Pause all"). It is the flag `downloads.queue_paused`
  alone: active jobs go back to `Queued`, and a job that was paused by itself stays `Paused`
  when the queue goes on. Reorder is drag and drop or
  "move to top".
- **When nothing can be stored** (a full disk, or a database of a newer version, which is
  read-only) the jobs are listed all the same, and none starts: at the first that would, the queue
  pauses with the `storage.*` error as its reason. When the jobs cannot even be read, every
  command of the queue answers with that error, never with an empty queue, and the next one
  tries again. No event tells of the queue before they could be read.
- A job is a duplicate if a non-cancelled job or an indexed file exists for the same
  show, episode and mode. Enqueuing a duplicate is refused per item with
  `downloads.duplicate`; a batch reports how many were skipped.
- A job always has an AniList ID. The page asks `catalog_identify` first for a show without
  one ([08](08-metadata-and-trackers.md)).
- When a wrong match is corrected, the jobs of the show move with it and get the new title. If
  that gives two jobs for one episode, the one that is further along stays and the other is
  cancelled.
- When the address of a show turns out to be another show's and the ID stays, what came from it is
  no good: for jobs that did not go along to another ID, and after "Wrong show?" with another source
  result, or "Match to AniList" with a show that had another address
  ([08](08-metadata-and-trackers.md)). Whoever picks another address there has said that the show
  was wrong. That holds for a result with the same title too: from another search it can be
  another show, and to keep a wrong file is worse than to load a right one again.
  The jobs of the show then start over in both versions, since a show has one address for sub and
  dub: their files are deleted and they go back to `Queued`, a `Failed` one too. A `Paused` one
  stays paused, and a `Completed` one keeps its file. When it was a resolve that found out, a job
  that is just `Resolving` goes on, because it sees for itself that its links are wrong
  ([Resolve](#2-resolve)).

## Running a job

### 1. Before starting

- **Tools:** yt-dlp and ffmpeg must be known to `tools`. Missing ffmpeg is fatal for the
  job (`downloads.tool_missing`); missing yt-dlp only removes the preferred path. One that was
  missing is looked for again at each start of a job, and one that could not be started at the
  next: it may have been installed since. The oldest
  versions are yt-dlp 2024.01.01 and ffmpeg 5.0.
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

A resolve can reveal that the address was another show's ([08](08-metadata-and-trackers.md)). The
job then goes along to that show, or stays with its own when it was meant for it. In the second
case the links are the other show's: they are dropped, and the episode is resolved once more for
the show the job is of now. If those are of another show too, the job fails with
`engine.result_shifted`.

If the engine says `engine.no_sources` for dub, the job fails with that code; Moonreel
does not silently download the sub version.

### 3. Choose the tool

Same rule as ani-cli 5.2.4: **yt-dlp** when the link has no separate audio URL and yt-dlp
is available; otherwise **ffmpeg**.

**What yt-dlp would give to ffmpeg.** yt-dlp hands some streams on: encrypted ones it cannot read
(or, with AES-128 and without the Python package pycryptodomex, only very slowly), and those whose
picture and sound it would have to join. Under yt-dlp ffmpeg reports no progress, so a good
download would count as stalled, and nobody would see that a segment is missing. yt-dlp is
therefore never told where ffmpeg is. When it says that it needs it ("will be delegated to",
"decryption will be performed natively", "The formats won't be merged"), Moonreel ends it before
the first fragment and downloads the same link with ffmpeg as described below. The job then shows
ffmpeg as its tool.

**ffmpeg and a proxy.** ffmpeg reads `http_proxy` alone, for `https` addresses too, and only
one that is written `http://`. It ignores every other proxy, `all_proxy` included, and connects
directly without a word. A job that needs ffmpeg is therefore refused with
`downloads.proxy_unsupported` when the proxy in force is of another kind: the setting
`network.proxy`, or, while that is empty, any of the proxy variables of the system
([G58](17-decisions.md)). It is not tried again by itself. The same goes for a stream that yt-dlp
says it needs ffmpeg for, also one that it could decrypt slowly: it would fetch far ahead, say
nothing while it decrypts, and be ended as stalled. All other yt-dlp jobs are unaffected.

### 4. Download

Part files live in `downloads.temp_dir` (default: a `.moonreel-tmp` folder inside the
download folder, so the final move is a rename on the same volume) under
`moonreel-<job id>/`. The temp folder is stored in the job, so a changed setting does not lose
the parts of older jobs.

Both tools run with the job folder as their working directory and get only the variables listed
in [03](03-architecture.md#process-and-threading-model).

**yt-dlp**

```
yt-dlp --ignore-config
       --ffmpeg-location no-ffmpeg     # a name that does not exist
       [--add-headers "Referer:<referer>"]
       [--add-headers "Origin:<origin>"]
       --no-skip-unavailable-fragments
       --fragment-retries 10
       -N <downloads.fragments>
       --fixup never
       -o "video.mp4"
       --newline --no-playlist
       --progress-template "download:MRDL|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(progress.fragment_index)s|%(progress.fragment_count)s"
       [--limit-rate <bytes per second for one connection>]
       -- <url>
```

Differences from ani-cli, each deliberate:

| ani-cli | Moonreel | Why |
|---|---|---|
| `--fragment-retries infinite` | `10` | An expired link would otherwise hang the job forever; Moonreel re-resolves and retries instead |
| `-N 16` | `downloads.fragments`, default 8 | Two jobs run at once by default, so 8 each opens the same 16 connections one ani-cli download does. A setting, so a user can be gentler or faster |
| `-P <download dir>` and name from the title | The job folder as working directory and a fixed name | yt-dlp replaces variables in a `-P` folder: one with `$HOME` in its name was written somewhere else. The final name is applied in step 6, after sanitising |
| `--referer` | `--add-headers` for both headers | The old option is deprecated |
| (the user's configuration is read) | `--ignore-config` | One option in it can change the output, the format or the progress lines |
| (yt-dlp repairs the container) | `--fixup never`, and Moonreel does it | See "The container" below |
| (no progress output) | `--newline` and a progress template | Machine-readable progress |

`--limit-rate` counts for **each connection**. Moonreel divides `downloads.speed_limit` by the
number of connections of an HLS job, so that the figure holds for the job as a whole. A single
file comes over one connection and gets the whole figure.

**Progress lines** start with `MRDL|`; fields may be `NA`. Received bytes and estimates go up and
down, because fragments that are begun again are counted again: Moonreel never shows less than
before. Any other output may hold the address of the stream. It is read for the causes in
[Errors](#errors) and then dropped: it is never logged, stored or shown. Exit code 0 means
success. The code of a failure is always 1, so the cause is in the text alone.

**The container.** What yt-dlp joins from HLS is an MPEG transport stream under the name
`video.mp4`. yt-dlp can repair that itself, but does not do it again when it is stopped in the
middle: the next run says "already downloaded" and leaves the stream as it is. Moonreel therefore
looks at the first bytes and runs the step itself, still in `Downloading`:

```
ffmpeg -nostdin -hide_banner -loglevel warning -progress pipe:1 -nostats
       -i file:video.mp4 -map 0 -dn -ignore_unknown -c copy -y unfinished.mp4
```

`unfinished.mp4` then takes the name `video.mp4`. After a stop in between the next run finds
`video.mp4`, asks neither the engine nor yt-dlp, and does only this step.

#### Resuming

yt-dlp continues from the fragments it has joined, also when the address has changed (spike
[S6](appendix-b-open-spikes.md#s6-resuming-a-download-with-a-fresh-link)). It does **not** notice
when the stream behind the new address is another one or is cut differently: it ends with 0 and
leaves a broken file. So `parts.json` in the job folder says what the parts belong to: server,
quality, tool, HLS or not, and the number of fragments (for a single file the size). That number
is written down while yt-dlp runs, as soon as it has named it: in its line "Total fragments", or
else in a progress line. No address is in the record. The parts are deleted and the download
starts over when

- any of these differs from what the job is to come from now. The number of fragments is known
  only when yt-dlp runs, so yt-dlp is stopped when it names another one, and started again;
- yt-dlp goes on with parts of an HLS stream and ends well without having named a number. With
  fewer fragments in the new playlist than were joined before, it fetches nothing, reports no
  progress and calls the old parts the whole video;
- there is a `video.mp4.part` of an HLS stream, and the record has no number of fragments;
- there is one without a readable `video.mp4.ytdl`, which a kill at a bad moment can leave.
  yt-dlp would put the whole stream behind the old bytes;
- yt-dlp says "Did not get any data blocks" about parts that were there before;
- the record is missing, or is of a job of an older database with the same number.

A `lock` file in the job folder is the standard input of every tool. While a tool that a killed
Moonreel left behind still holds it, nobody else writes there; after 5 s the folder is replaced.

What this does not find: another stream with the same server, quality and number of fragments,
and a kill in the instant between the writing of a fragment and of the state file, which gives
one fragment twice.

**ffmpeg**

```
ffmpeg -nostdin -hide_banner -loglevel warning -progress pipe:1 -nostats
       [-extension_picky 0]
       -referer <referer> -headers "Origin: <origin>\r\n"
       -i <url>
       [[-extension_picky 0] -referer <referer> -headers "Origin: <origin>\r\n" -i <audio url>]
       -c copy
       -y unfinished.mp4
```

- The file becomes `video.mp4` only after exit code 0. After anything else it is deleted: a
  stopped ffmpeg leaves a file that plays and is too short.
- `-extension_picky 0` is added only for HLS links and only when
  `ffmpeg -hide_banner -h demuxer=hls` lists `extension_picky` (checked once per ffmpeg
  binary and cached). This is ani-cli's rule.
- `-headers` is omitted when there is no origin.
- `-progress pipe:1` prints `key=value` blocks (`out_time_us`, `total_size`, `speed`,
  `progress=continue|end`). `progress=end` comes after SIGTERM too and proves nothing. Percentage
  is `out_time` divided by the expected duration (AniList's `duration`); when no duration is known
  the UI shows bytes and elapsed time without a percentage.
- **ffmpeg leaves out a segment it cannot get, and still ends with 0.** The only sign is the
  warning "Failed to open segment <n> of playlist <m>". No retries are set
  (`-seg_max_retry`, which ffmpeg 5 does not have, is 0 by default), so in every version the
  first failure is a skipped segment. Moonreel then stops it and fails the job with
  `downloads.tool_failed`.
- **ffmpeg has no speed limit** and one connection: `downloads.speed_limit` and
  `downloads.fragments` mean nothing for it.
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

Termination (Unix): SIGINT to the process group, SIGTERM after 1 s, SIGKILL after another 4 s.
SIGINT comes first because yt-dlp then still writes down how far it has come; Python does not
handle SIGTERM. On Windows the job object is terminated. The group is killed as a whole also when
the tool itself has ended and a child of it has not.

**Automatic retries.** A job that fails in `Resolving` or `Downloading` is retried up to
`downloads.retries` times (default 3) with waits of 30 s, 2 min and 10 min, resolving
again each time. While it waits it is `Queued` with the time of the next try, other jobs go
first, and Retry starts it at once. Resume and Retry start the count anew. These codes are not
retried, because trying again without a change cannot help:

- `engine.no_sources`, `engine.no_episodes`, `engine.invalid_episode`,
  `engine.episode_not_released`: the source has answered;
- `engine.no_pack`, `engine.pack_invalid`, `engine.runtime_missing`, `engine.dependency_missing`:
  the engine cannot run;
- `downloads.disk_full`, `downloads.tool_missing`, `downloads.file_exists`,
  `downloads.permission_denied`, `downloads.proxy_unsupported`, `app.internal`.

A full disk pauses the whole queue and blames no job: the one that met it goes back to `Queued`
and goes on when the queue does. If three different jobs fail in a row with engine errors, the
queue pauses, and what downloads already goes on. An answer of the engine in between, also one
such as `engine.no_sources`, starts the count anew. The queue does not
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
- `target_path` is worked out from the template at enqueue, and changing the template later
  affects new jobs only. The one token that is not known then, `{quality}`, stays in it as it is
  until the job finishes. This build has no naming yet: its jobs have an empty `target_path`, and
  get theirs from the template that is set when they finish.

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
- `pause`: jobs go to `Queued` and the app quits; they continue on next launch, once the window
  is there.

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
| `downloads.stalled` | No progress for 120 s: neither bytes nor fragments nor time grew, whether or not lines still come | yes (process is killed first) |
| `downloads.output_invalid` | Verification failed | yes, once |
| `downloads.permission_denied` | Cannot write to the folder | no |
| `downloads.proxy_unsupported` | The job needs ffmpeg, which cannot use the proxy in force | no |
| `downloads.pause_restarts` | Informational | |
| any `engine.*` | From resolve | per the list above |
