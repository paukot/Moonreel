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
    pub subtitle_warning: Option<SubtitleWarning>, // FetchFailed | KeptBeside
    pub attempts: u32,
    pub error: Option<CommandError>,
    pub retry_at: Option<i64>,         // a job in the queue that has to wait first
    pub downloaded: bool,              // the video in the job folder is whole; only the finish is left
    pub temp_dir: PathBuf,             // decided at enqueue; the job folder is inside it
    pub target_path: PathBuf,          // final file, fixed at enqueue but for {quality}
    pub placing: Option<Placing>,      // set just before the target folder is touched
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
| `Finishing` | Check, mux, move | yes | → `Queued`, and from there straight back to `Finishing` if the video is still in the job folder; the finishing step is repeatable |
| `Paused` | Stopped by the user, this job alone. A queue-wide pause puts jobs back to `Queued` | yes | stays |
| `Failed` | Gave up; `error` says why | yes | stays |
| `Completed` | File is in place and indexed | yes | the row is deleted: it leaves the queue view after the session, and the file stays in the library |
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
- The queue of the last run goes on by itself at the start of the app, once the first-run setup
  is finished ([02](02-screens-and-flows.md#first-run-setup)); where nothing can be stored there
  is no setup to wait for.
- **When nothing can be stored** (a full disk, or a database of a newer version, which is
  read-only) the jobs are listed all the same, and none starts: at the first that would, the queue
  pauses with the `storage.*` error as its reason. When the jobs cannot even be read, every
  command of the queue answers with that error, never with an empty queue, and the next one
  tries again. No event tells of the queue before they could be read.
- A job is a duplicate if a job that is neither cancelled nor completed, or an indexed file that is
  there, exists for the same show, episode and mode. A file that is gone does not count, nor does one
  that was kept although it is too short ([Finish](#6-finish)): that one stays until the new
  one takes its place. Enqueuing a duplicate is refused per item with
  `downloads.duplicate`; a batch reports how many were skipped. A file that a job has just placed
  itself, and that is not indexed yet, never counts against that job.
- A job always has an AniList ID. The page asks `catalog_identify` first for a show without
  one ([08](08-metadata-and-trackers.md)).
- When a wrong match is corrected, the jobs of the show move with it and get the new title. If
  that gives two jobs for one episode, the one that is further along stays and the other is
  cancelled.
- When the address of a show turns out to be another show's and the ID stays, what came from it is
  no good: for jobs that did not go along to another ID, and after "Wrong show?" with another source
  result, or when an address is given to an AniList entry that had another one
  ([08](08-metadata-and-trackers.md)). Whoever picks another address there has said that the show
  was wrong. That holds for a result with the same title too: from another search it can be
  another show, and to keep a wrong file is worse than to load a right one again.
  The jobs of the show then start over in both versions, since a show has one address for sub and
  dub: their files are deleted and they go back to `Queued`, a `Failed` one too. A `Paused` one
  stays paused, and a `Completed` one keeps its file. When it was a resolve that found out, a job
  that is just `Resolving` goes on, because it sees for itself that its links are wrong
  ([Resolve](#2-resolve)). Where an address comes to an entry together with the jobs of the show it
  was taken from, only the jobs that the entry had before start over.

## Running a job

### 1. Before starting

- **Tools:** yt-dlp and ffmpeg must be known to `tools`. Missing ffmpeg is fatal for the
  job (`downloads.tool_missing`); missing yt-dlp only removes the preferred path. One that was
  missing is looked for again at each start of a job, and one that could not be started at the
  next: it may have been installed since. The oldest
  versions are yt-dlp 2024.01.01 and ffmpeg 5.0.
- **Disk space:** the volume of the temporary folder must have at least
  `downloads.min_free_space` (default 2 GB of 10⁹ bytes) free, plus what this job and those that
  run still lack. The target volume needs the floor and this job. How large an episode is, nobody
  knows before: 360p 120 MB, 480p 180 MB, 720p 320 MB, 1080p and "best" 600 MB per 24 minutes, scaled
  by the length of the episode. If there is less, the whole queue pauses with
  `downloads.disk_full`. A system that does not say how much is free stops nothing.
- **Folder:** if something Moonreel does not know has the name of the final file, it is not
  overwritten: the job fails with `downloads.file_exists` before anything is loaded. The user may
  take that file for the episode ("Add to library": it is checked like a download and not
  touched) or have it replaced ("Replace": it goes to the trash, and is overwritten where there is
  none).

### 2. Resolve

`engine.resolve` for the job's show, episode and mode, then the quality rule from
[04](04-engine-ani-cli.md#choosing-a-link). Record `quality_actual`. Links are never
stored; every start and every resume resolves again.

**Subtitles** are fetched here, while the link is fresh, so that the finish needs neither the engine
nor a network. If the link has a subtitle URL and handling is not `None`, the engine's curl fetches
it with the script's user agent (reported by the engine,
[04](04-engine-ani-cli.md#output-protocol-bridge-protocol-1); omitted if unknown), the link's referer
and origin, over HTTP and HTTPS only, within 20 seconds and up to 5 MB. ffmpeg makes an empty
track of an error page and ends well, so the text is looked at first: WebVTT, SubRip and ASS
with at least one line are taken, and lie in the job folder as `subs.<vtt|srt|ass>`. A failed
fetch is not fatal: the job goes on without subtitles, and its row says so
(`subtitle_warning = fetch_failed`).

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
- `engine.no_pack`, `engine.pack_invalid`, `engine.pack_revoked`, `engine.runtime_missing`,
  `engine.dependency_missing`: the engine cannot run;
- `downloads.disk_full`, `downloads.tool_missing`, `downloads.file_exists`,
  `downloads.permission_denied`, `downloads.proxy_unsupported`, `downloads.output_invalid`,
  `app.internal`.

A video that fails the check of the finish is loaded once more from the start, at once and without
counting as a retry: the tool would take the same file for finished otherwise. The second time the
job fails with `downloads.output_invalid`. Retry after `downloads.permission_denied` takes the folders
that are set by then.

A full disk pauses the whole queue and blames no job: the one that met it goes back to `Queued`
and goes on when the queue does. If three different jobs fail in a row with engine errors, the
queue pauses, and what downloads already goes on. An answer of the engine in between, also one
such as `engine.no_sources`, starts the count anew. The queue does not
raise the engine banner itself: those failures are engine operations like any other and
count towards the health rule in [04](04-engine-ani-cli.md#health), which alone decides
the banner.

### 6. Finish

It takes no slot, asks nobody, and can be repeated after a crash at any point. Pause, cancel, a
start-over and the end of the app stop it like a download.

1. **Check** the video. It is larger than 1 MB. If `ffprobe` lies beside the ffmpeg in use, it also
   has to be an MP4 file with a picture, sound and a length, and to have something near its end:
   what the head of a file says stays when the rest is cut off. Then the length:
   - where AniSkip has said how long this very episode is ([05](05-player.md)), at least 90 % of it;
   - else at least half of what AniList gives for the show. A first episode is often longer and
     a special shorter, so this only finds what is badly cut.

   Longer is never wrong. A video that is only too short says so with `found_s` and `expected_s`, and
   the user may keep it ([Keep anyway]). It is then marked as possibly incomplete for as long as it is
   in the library, and a new download of the episode takes its place.
2. **Subtitles**, if there are any in the job folder:
   - `Embed` (default):
     `ffmpeg … -i video.mp4 -f <kind> -i subs.<kind> -map 0 -map -0:s -map 1 -c copy -c:s mov_text -metadata:s:s:0 language=eng unfinished.mp4`,
     which takes the place of `video.mp4` when it passes the check too. If not, they stay beside the
     video, and the row says so (`subtitle_warning = kept_beside`).
   - `Sidecar`: `<final name>.en.<vtt|srt|ass>` beside the video, or `.en.2.` and so on where a
     file of the user has that name.
3. **Ask the queue**, which alone knows whether the job is still wanted. It stores what is about to
   be placed (`placing`: size and subtitles) and only then says yes.
4. **Move** the sidecar, then the video, to `target_path`. On another volume it is copied as
   `.moonreel-<id>.part` in the target folder, checked for its size and then renamed, and the
   video in the job folder is deleted. A name that somebody took in the meantime is
   `downloads.file_exists`.

   So after a crash a file with the name and size of `placing` is known to be Moonreel's when the
   video is gone from the job folder. While it is still there, a file that was to be replaced may be
   the old one, for the same episode can come out at the same size: the finish then places the video
   anew.
5. **Index** the file and complete the job in one transaction
   ([07](07-data-and-storage.md#schema-version-1)), emit `moonreel://library/changed`, and delete the job
   folder last.
6. **Notify** if `notifications.download_finished` is on: one OS notification per
   finished batch, not per episode.

A job that is cancelled or started over in the moment its file is placed takes the file back, by
`placing` and only when the video has left the job folder. A crash between the last two steps of a
copy to another volume can therefore leave a file behind, but never costs the user one.

A job folder without a job is deleted at the start only when it has the name, the lock and the
record of one, no program holds the lock, and nothing was written for 30 days.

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
| `{quality}` | Actual quality (`1080p`), or empty when the source does not say |
| `{year}` | Start year from AniList, or empty. A pair of brackets around nothing goes with it |
| `{anilist_id}` | The ID |

Rules:

- The template ends in `.mp4`, contains `{episode}` in some form, knows no other tokens, has at most
  five segments, none of them empty, `.` or `..`, no `\` and no `/` at its beginning. A template that
  breaks a rule is refused.
- Each value is cleaned before it is put in, so a title that holds `{episode}` or `/` does nothing.
  Cleaning: Unicode NFC; `<>:"/\|?*` and control characters become `_` (ani-cli's set);
  marks that cannot be seen go, except the joiners that emoji and some scripts need; runs of
  whitespace become one space; spaces at both ends and dots at the end go; a dot at the beginning,
  which would hide the file, becomes `_`.
- Windows reserved names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`9`, `LPT1`–`9`, also with `¹²³` and before
  an ending such as `.txt`) get a `_`. An empty segment becomes `_`.
- A segment has at most 120 UTF-8 bytes, and the name of a file 96 before its ending, so that additions
  and the ending of a subtitle file fit. Only the title gets shorter, never within a character with
  its marks; episode, mode, quality, ID and ending stay.
- The same rules hold on every OS so a library moves between systems unchanged. For the same reason
  two names count as one when they differ only in capitals or in Unicode form.
- **Two episodes with one name.** When another job or an indexed file has the path, the file gets an
  addition before `.mp4`: ` (dub)` or ` (sub)` against the other version of the show, ` [<AniList ID>]`
  against another show, both where both are needed. The folder is shared.
- `target_path` is worked out from the template at enqueue, and changing the template or the folder
  later affects new jobs only. The one token that is not known then, `{quality}`, stays in it as it is
  until the job finishes. A job whose video was dropped, because it failed the check or came from
  another address, is named anew like a new one: the next video can have another quality. Not one that is to replace a
  file: that word of the user holds for the file with this name and for no other.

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
  removed, so a detached drive does not wipe the index, and the mark goes when the file is back. A
  size that has changed is stored. "Clean up missing" (`downloads_clean_missing`) looks for the marked
  ones once more and forgets those that are still gone.
- **Delete** moves the file and its subtitle file to the OS trash, after a confirmation. It is never
  deleted for good unasked: where there is no trash, or it does not take the file, the answer is
  `downloads.trash_unavailable`, and the page asks again. Only Linux has the trash so far, through the
  desktop's own library.
- **Remove from list** is for a file that is gone. It looks once more first: one that is back stays, its
  entry is put right and the page says so. No file is ever touched by it.
- **Reveal** asks the file manager over D-Bus (`org.freedesktop.FileManager1`) to show the file. Where
  none answers, and on other systems, the folder is opened.
- Files the user drops into the folder by hand are not imported in 1.0.

## Enqueueing from the UI

The "Download" dialog on a show page ([02](02-screens-and-flows.md#download-dialog)):

| Choice | Options |
|---|---|
| Episodes | This episode; selection; range (from–to); all; all unwatched |
| Version | Sub or dub (default from `playback.mode`) |
| Quality | Best; 1080p; 720p; 480p; 360p; worst (default from `downloads.quality`) |
| Subtitles | Embed; separate file; none |

A batch larger than 50 episodes asks for confirmation and states the estimated size
(`downloads_estimate`, by the same rule as [Before starting](#1-before-starting)).

## Closing the window with downloads running

Setting `downloads.on_close`: `ask` (default), `continue`, `pause`. It is asked for only
while downloads continue: a job runs, or waits, for a retry too, in a queue that is not paused.
The table of the cases is in [02](02-screens-and-flows.md#window-and-os-behaviour).

- `continue`: the window hides, a tray icon appears with progress, "Open Moonreel",
  "Pause all" and "Quit". "Pause all" turns into "Resume all", and the icon and the app stay.
  When nothing continues for any other reason, because the queue is empty, only failed jobs
  are left or it has paused itself, the app says so ([Batches](#batches)) and then quits if the
  window is still hidden ([G16](17-decisions.md)). A tray is there only if something on the desktop shows icons: the
  desktop is asked when the window is closed, and without one the window is only minimised.
- `pause`: jobs go to `Queued` and the app quits; they continue on next launch, once the window
  is there. Where a controlled player keeps the app, the queue is held instead: what runs goes
  back into the queue and nothing starts, until the window is there again. This is not a stored
  pause.

## Keeping the computer awake

While downloads continue (as above, retry waits included) and `downloads.prevent_sleep` is on
(the default), the computer is kept from suspending. On Linux a logind `sleep` lock of mode
`block` does it: it refuses every suspend request, one made by hand too. The screen still turns
off and locks, and closing a laptop's lid still suspends. Where there is no logind, the desktop
portal is asked to hold off suspend. Where neither is there, the computer may sleep; that never
fails a download. No lock is held while the queue is paused or held. The lock goes when the app
does, however it ends. Windows and macOS follow with those systems.

## Batches

A batch is what happens since there was last nothing left to do: jobs added meanwhile count
to it. The tray says how many of it are done, out of how many, and how far the whole is; a job
paused by hand is left out of both until it goes on. A batch is known only for one run of the
app: after a restart its counts are those of what was left.

What stops a batch decides what becomes of it. When a job paused by hand stops it, nothing
is said and the batch waits for that job; when the last running job ends, the batch is over with
what it has, and a job that is still paused is not part of the next one.

With `notifications.download_finished` on (the default), one notification says when the
downloads go no further by themselves:

| When nothing continues because | Notification |
|---|---|
| nothing is left to run, and at least one job got its file or failed | "Downloads finished", with how many were downloaded and, if any, how many failed |
| the queue paused itself: the disk is full, several downloads failed one after another, or the database could not be used | "Downloads stopped", with the reason |
| the user paused the queue or the last job that was going on, or took away what was left without any of the batch being over | none |

While the window is hidden, Moonreel then stays until the notification is closed, and at most
a minute; the tray icon stays with it. A click brings the window back on Downloads, and the
app stays. Where nothing shows notifications, or they are off, it quits at once.

## Errors

| Code | Cause | Retried automatically |
|---|---|---|
| `downloads.tool_missing` (param `tool`; from `downloads_estimate` also the command that installs it where there is no ffmpeg at all, `command` and `family`, or for one that is too old `reason` and `needed`) | ffmpeg not found, or neither tool found | no |
| `downloads.disk_full` (params `free`, `needed`, in bytes, where known) | Below the free-space floor, or a write failed with "no space" | no; queue pauses |
| `downloads.file_exists` (param `path`) | Target path occupied by an unknown file | no |
| `downloads.duplicate` | Already queued or downloaded | no |
| `downloads.tool_failed` (params `tool`, `exit_code`) | Tool exited non-zero | yes |
| `downloads.stalled` | No progress for 120 s: neither bytes nor fragments nor time grew, whether or not lines still come | yes (process is killed first) |
| `downloads.output_invalid` (params `found_s`, `expected_s`, only when it is just too short) | The check of the finish failed | started over once |
| `downloads.permission_denied` (param `path`) | Cannot write to the folder | no |
| `downloads.trash_unavailable` | Delete: there is no trash for the file, or it does not take it | |
| `downloads.file_missing` | Reveal: the file is gone. It is marked as missing | |
| `downloads.proxy_unsupported` | The job needs ffmpeg, which cannot use the proxy in force | no |
| `downloads.pause_restarts` | Informational | |
| any `engine.*` | From resolve | per the list above |
