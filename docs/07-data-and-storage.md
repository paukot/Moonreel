# 7. Data and storage

## Where things live

Paths come from Tauri's path API with the bundle identifier `dev.moonreel.client`
([D1](17-decisions.md)).

| Kind | Linux | Windows | macOS |
|---|---|---|---|
| Data | `~/.local/share/dev.moonreel.client/` | `%APPDATA%\dev.moonreel.client\` | `~/Library/Application Support/dev.moonreel.client/` |
| Cache | `~/.cache/dev.moonreel.client/` | `%LOCALAPPDATA%\dev.moonreel.client\` | `~/Library/Caches/dev.moonreel.client/` |
| Logs | `<data>/logs/` | `<data>\logs\` | `~/Library/Logs/dev.moonreel.client/` |
| Downloads (default) | `$XDG_VIDEOS_DIR/Moonreel` | `%USERPROFILE%\Videos\Moonreel` | `~/Movies/Moonreel` |

**Folders of an older identifier.** A build from before `dev.moonreel.client` kept its files
under `dev.moonreel.app`, and nothing moves them. On Linux, with Moonreel not running, rename
the three folders (under `$XDG_DATA_HOME`, `$XDG_CONFIG_HOME` and `$XDG_CACHE_HOME` where
those are set):

```sh
mv -T ~/.local/share/dev.moonreel.app ~/.local/share/dev.moonreel.client
mv -T ~/.config/dev.moonreel.app ~/.config/dev.moonreel.client
mv -T ~/.cache/dev.moonreel.app ~/.cache/dev.moonreel.client
```

Where both names exist, Moonreel reads only the new one. It neither merges nor removes the
old one, and "Delete all data" leaves it too. With `-T`, `mv` refuses a new folder that holds
anything, where it would put the old one inside it: move the new one out of the way first.

```
<data>/
  moonreel.db                 SQLite database (WAL mode)
  engine/
    packs/<pack_id>/          ani-cli, moonreel-bridge.sh, pack.json
  tools/
    <tool>/<version>/         managed tools (see 11): files/ and installed.json
    .partial/moonreel-…/      one that is being installed; removed at startup
  secrets.json                only when no OS keychain exists (0600)
  logs/moonreel.log.<date>    one file per day, the newest seven kept
  WebKitCache/, storage/, …   what the WebView keeps for itself (seen on Linux)
<cache>/
  images/<2 hex>/<sha256>     posters and banners
  moonreel-scratch/           engine scratch folder; emptied at startup
  downloads-tmp/              only if the user points the temp folder here
```

Nothing is written outside these folders and the download folder, with six exceptions:

- the window-state file of `tauri-plugin-window-state` ([19](19-stack.md#rust)), which
  the plugin keeps in the app's own config folder as `.window-state.json`
  (`~/.config/dev.moonreel.client/` on Linux). "Delete all" has to include it;
- files saved through an OS dialog the user confirmed (library export, diagnostics), which
  may not lie in a folder of Moonreel's own ([Reset and uninstall](#reset-and-uninstall));
- the trash of the system, when the user deletes or replaces a downloaded file;
- the control socket for external players on Linux and BSD, in
  `$XDG_RUNTIME_DIR/moonreel/` (on macOS it sits in the cache folder, and Windows uses a
  named pipe; [05](05-player.md#starting));
- the registration of the `moonreel://` link scheme, which the installer or the first
  start writes where the OS keeps such things (a desktop file on Linux, the per-user
  registry on Windows, the app bundle's own `Info.plist` on macOS);
- ani-cli's own history file, only when the write-back setting is on
  (`library.anicli_writeback`, [G7](17-decisions.md)).

## Database

SQLite through `sqlx` ([D15](17-decisions.md)), with the SQLite library compiled in:
`journal_mode = WAL`, `foreign_keys = ON`, `synchronous = NORMAL`, a busy timeout of 5 s.
Writes go through a pool of one connection and reads through a small read-only pool.
Queries use sqlx's runtime functions (`query`, `query_as`, `query_scalar`), not its
compile-time macros, so building needs no database ([19](19-stack.md#rust)). Times are UTC, stored as integer Unix seconds unless noted.
JSON columns hold UTF-8 JSON text.

### Migrations

- Numbered SQL files `crates/storage/migrations/NNNN_name.sql`, applied in order inside
  one transaction each; the current number is stored in `PRAGMA user_version`. A small
  runner in `crates/storage` does this; sqlx's own migrator, which keeps a table of its own, is not used.
- Before applying any migration to an existing database, write a copy with
  `VACUUM INTO`, which gives one consistent file whatever the state of the write-ahead
  log. The target is the full path `<data>/moonreel.db.bak-<old version>`, because SQLite
  resolves a bare file name against the working directory. It runs outside any
  transaction, writes to a temporary name first and is then renamed, so a copy left by a
  failed attempt is replaced. Keep the two most recent.
- A migration cannot switch `PRAGMA foreign_keys` (SQLite ignores it inside a
  transaction). One that rebuilds a table is marked so the runner switches it off before
  the transaction, runs `PRAGMA foreign_key_check` before the commit, and switches it on
  again.
- A database with a version **higher** than the app knows is opened read-only and the app
  shows "This data was written by a newer Moonreel" with a link to the [releases page](https://github.com/paukot/Moonreel/releases) (the link is not built yet); it
  never downgrades data.
- Every migration has a test that starts from the previous schema with sample rows.

### Schema (version 1)

This is the whole schema as it stands at 1.0, not the content of the first migration.
The tables arrive over several migrations in roadmap order ([16](16-roadmap.md)).

```sql
-- Catalog cache: one row per AniList entry Moonreel has seen.
CREATE TABLE shows (
  anilist_id      INTEGER PRIMARY KEY,
  mal_id          INTEGER,
  kitsu_id        INTEGER,
  title_romaji    TEXT,                            -- a stub keeps the source's title here, until AniList fills the row
  title_english   TEXT,
  title_native    TEXT,
  synonyms        TEXT NOT NULL DEFAULT '[]',     -- JSON array
  format          TEXT,                            -- TV, MOVIE, OVA, ONA, SPECIAL, TV_SHORT
  status          TEXT,                            -- FINISHED, RELEASING, NOT_YET_RELEASED, CANCELLED, HIATUS
  episodes_total  INTEGER,
  duration_min    INTEGER,
  season          TEXT, season_year INTEGER,
  start_date      TEXT, end_date TEXT,             -- ISO dates, may be partial
  genres          TEXT NOT NULL DEFAULT '[]',
  score           INTEGER,                         -- AniList averageScore, 0-100
  synopsis        TEXT,                            -- plain text, HTML stripped
  cover_url       TEXT,                            -- AniList's `large` cover, for cards
  cover_url_extra_large TEXT,                      -- its `extraLarge` one, for the show page
  cover_color     TEXT, banner_url TEXT,
  next_airing_episode INTEGER, next_airing_at INTEGER,
  relations       TEXT NOT NULL DEFAULT '[]',      -- JSON: [{anilist_id, relation, title_romaji, title_english, format}], anime only
  is_adult        INTEGER NOT NULL DEFAULT 0,      -- flagged: in no list; at most its name is kept (08)
  fetched_at      INTEGER NOT NULL DEFAULT 0,      -- for cache TTL; 0 = never fetched (a stub)
  seen_at         INTEGER NOT NULL DEFAULT 0,      -- AniList's last answer about the show, a list included
  detail_level    INTEGER NOT NULL DEFAULT 0       -- 0 = list fields only, 1 = full
);
CREATE INDEX shows_mal ON shows(mal_id);

-- How the engine addresses a show, per provider. One row can hold an address for each engine
-- mode; the other one stays when an address is written.
CREATE TABLE source_refs (
  anilist_id   INTEGER NOT NULL,
  provider     TEXT    NOT NULL,
  kind         TEXT    NOT NULL,                   -- 'bridge' | 'fallback': the one written last
  token        TEXT,                               -- bridge
  query        TEXT, result_index INTEGER,         -- fallback
  source_title TEXT,                               -- the source's own title, in both modes
  verified     INTEGER NOT NULL DEFAULT 0,         -- 1 when the source gave the AniList id: with a bridge result or a resolve
  confidence   REAL,                               -- title-match score: the ID itself is a guess. NULL when the ID is known, also while the address is not verified
  needs_check  INTEGER NOT NULL DEFAULT 0,         -- 1: a tentative match, shown with "Check match". A near tie can score high, so confidence alone does not say it
  manual       INTEGER NOT NULL DEFAULT 0,         -- set by "Wrong show?"
  updated_at   INTEGER NOT NULL,                   -- for a guess or a choice: since when it stands for this ID and address
  imported     INTEGER NOT NULL DEFAULT 0,         -- 1 once an import brought rows under this ID
  PRIMARY KEY (anilist_id, provider)
);

-- Episode lists from the engine (cache with a timestamp).
CREATE TABLE source_episodes (
  anilist_id   INTEGER NOT NULL,
  provider     TEXT    NOT NULL,
  mode         TEXT    NOT NULL,                   -- 'any' when the pack's mode_scope is 'links' (ani-cli 5.2.4); else 'sub' | 'dub'
  episodes     TEXT    NOT NULL,                   -- JSON array of episode-number strings, in order
  fetched_at   INTEGER NOT NULL,                   -- 0 = from another pack, counts as old
  PRIMARY KEY (anilist_id, provider, mode)
);

-- Search results that have no AniList match yet (fallback mode) get a local id. The same
-- provider, query, index and title keep their row. A show found again at another place takes
-- its row there, so two ids can lead to one address.
CREATE TABLE unmatched_shows (
  local_id     INTEGER PRIMARY KEY AUTOINCREMENT,
  provider     TEXT NOT NULL, query TEXT NOT NULL, result_index INTEGER NOT NULL,
  source_title TEXT NOT NULL,
  created_at   INTEGER NOT NULL                    -- when a search last gave this result
);                                                 -- rows older than 30 days are deleted at start

-- Per-episode progress. The source of truth for resume and watched marks.
CREATE TABLE watch_progress (
  anilist_id   INTEGER NOT NULL,
  episode      TEXT    NOT NULL,                   -- '7', '12.5'
  episode_sort REAL    NOT NULL,
  position_s   REAL    NOT NULL DEFAULT 0,
  duration_s   REAL,
  watched      INTEGER NOT NULL DEFAULT 0,
  watched_at   INTEGER,
  mode         TEXT,
  updated_at   INTEGER NOT NULL,
  PRIMARY KEY (anilist_id, episode)
);
CREATE INDEX watch_progress_recent ON watch_progress(updated_at DESC);

-- One row per sitting, for the History screen.
CREATE TABLE history_events (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  anilist_id   INTEGER NOT NULL,
  episode      TEXT    NOT NULL,
  started_at   INTEGER NOT NULL,
  ended_at     INTEGER,
  seconds_watched REAL NOT NULL DEFAULT 0,
  backend      TEXT    NOT NULL,                   -- a player.backend name, or unknown (imported)
  was_local    INTEGER NOT NULL DEFAULT 0,
  mode         TEXT                                -- sub | dub; NULL for a sitting stored before 0005
);
CREATE INDEX history_events_time ON history_events(started_at DESC);

-- The watchlist. One row per show the user has put on a list.
CREATE TABLE library_entries (
  anilist_id   INTEGER PRIMARY KEY,
  status       TEXT    NOT NULL,                   -- watching | planning | completed | paused | dropped
  progress     INTEGER NOT NULL DEFAULT 0,         -- count of episodes watched, as trackers define it
  score        INTEGER,                            -- 0-100 internal scale, NULL = unscored
  started_on   TEXT, finished_on TEXT,             -- ISO dates
  rewatches    INTEGER NOT NULL DEFAULT 0,
  notes        TEXT,
  created_at   INTEGER NOT NULL,
  updated_at   INTEGER NOT NULL                    -- last LOCAL change; drives sync
);

-- Shows removed from Continue watching. One comes back when it is watched after that time.
CREATE TABLE continue_hidden (
  anilist_id   INTEGER PRIMARY KEY,
  hidden_at    INTEGER NOT NULL
);

CREATE TABLE tracker_accounts (
  tracker      TEXT PRIMARY KEY,                   -- 'anilist' | 'mal' | 'kitsu'
  user_id      TEXT NOT NULL, user_name TEXT NOT NULL, avatar_url TEXT,
  expires_at   INTEGER,                            -- access token expiry, if known
  client_id    TEXT,                               -- user-supplied client id (MAL fallback), else NULL
  score_format TEXT,                               -- the account's scoring scale
  connected_at INTEGER NOT NULL
  -- tokens are NOT here; see Secrets
);

-- What Moonreel last knew about the remote side, per tracker and show.
CREATE TABLE tracker_links (
  tracker         TEXT    NOT NULL,
  anilist_id      INTEGER NOT NULL,
  remote_media_id TEXT    NOT NULL,
  remote_entry_id TEXT,
  remote_status   TEXT, remote_progress INTEGER, remote_score INTEGER,
  remote_updated_at INTEGER,
  synced_local_updated_at INTEGER,                 -- library_entries.updated_at at last successful sync
  last_synced_at  INTEGER,
  local_removed   INTEGER NOT NULL DEFAULT 0,      -- 1: removed from the watchlist here but kept on the tracker; sync skips it
  PRIMARY KEY (tracker, anilist_id)
);

CREATE TABLE sync_queue (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  tracker      TEXT    NOT NULL,
  anilist_id   INTEGER NOT NULL,
  op           TEXT    NOT NULL,                   -- 'upsert' | 'delete'
  attempts     INTEGER NOT NULL DEFAULT 0,
  next_attempt_at INTEGER NOT NULL,
  last_error   TEXT,
  created_at   INTEGER NOT NULL,
  UNIQUE (tracker, anilist_id)                     -- newer intent replaces older
);

CREATE TABLE sync_conflicts (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  tracker      TEXT    NOT NULL,
  anilist_id   INTEGER NOT NULL,
  local_json   TEXT    NOT NULL, remote_json TEXT NOT NULL,
  created_at   INTEGER NOT NULL,
  UNIQUE (tracker, anilist_id)
);

CREATE TABLE downloads (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  anilist_id   INTEGER NOT NULL,
  title        TEXT    NOT NULL,
  episode      TEXT    NOT NULL, episode_sort REAL NOT NULL,
  mode         TEXT    NOT NULL,
  quality_pref TEXT    NOT NULL,                   -- 'best' | 'worst' | '1080' …
  subtitles    TEXT    NOT NULL,                   -- 'embed' | 'sidecar' | 'none'
  state        TEXT    NOT NULL,
  tool         TEXT,                               -- 'yt_dlp' | 'ffmpeg'
  received_bytes INTEGER NOT NULL DEFAULT 0, total_bytes INTEGER,
  quality_actual TEXT,
  attempts     INTEGER NOT NULL DEFAULT 0,         -- failures since the user last asked for it
  error_code   TEXT, error_params TEXT,
  not_before   INTEGER,                            -- when a retry is due
  downloaded   INTEGER NOT NULL DEFAULT 0,         -- the video in the job folder is whole
  temp_dir     TEXT    NOT NULL,                   -- where the job folder is, whatever is set later
  target_path  TEXT    NOT NULL DEFAULT '',        -- keeps {quality} until the finish; '' = not named yet
  placing      TEXT,                               -- JSON: {size_bytes, subtitles, sidecar, incomplete}; set once the target folder may be touched
  subtitle_warning TEXT,                           -- 'fetch_failed' | 'kept_beside'
  was_invalid  INTEGER NOT NULL DEFAULT 0,         -- failed the check of the finish once
  keeps_anyway INTEGER NOT NULL DEFAULT 0,         -- the user keeps a file that is too short
  conflict     TEXT,                               -- 'adopt' | 'replace': the user's word on a taken name
  order_index  INTEGER NOT NULL,
  created_at   INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
CREATE INDEX downloads_state ON downloads(state, order_index);

CREATE TABLE download_files (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  anilist_id   INTEGER NOT NULL,
  title        TEXT    NOT NULL,                   -- for a show AniList has not described
  episode      TEXT    NOT NULL, episode_sort REAL NOT NULL,
  mode         TEXT    NOT NULL,
  path         TEXT    NOT NULL UNIQUE,
  size_bytes   INTEGER NOT NULL,
  quality      TEXT,
  subtitles    TEXT    NOT NULL,                   -- 'embedded' | 'sidecar' | 'none'
  sidecar      TEXT,                               -- name of the subtitle file beside the video
  found_seconds REAL, expected_seconds REAL,       -- set: kept although it is too short
  missing      INTEGER NOT NULL DEFAULT 0,
  added_at     INTEGER NOT NULL,
  UNIQUE (anilist_id, episode, mode)
);

CREATE TABLE skip_times (
  mal_id       INTEGER NOT NULL,
  episode      TEXT    NOT NULL,
  segments     TEXT    NOT NULL,                   -- JSON: [{kind, start, end, episode_length}]
  fetched_at   INTEGER NOT NULL,
  PRIMARY KEY (mal_id, episode)
);

CREATE TABLE engine_packs (
  id           TEXT PRIMARY KEY,
  ani_cli_version TEXT NOT NULL, ani_cli_sha256 TEXT NOT NULL,
  provider     TEXT NOT NULL,
  bridge_protocol INTEGER, bridge_sha256 TEXT,
  origin       TEXT NOT NULL,                      -- 'bundled' | 'signed' | 'untested'
  state        TEXT NOT NULL,                      -- 'installed' | 'active' | 'revoked'
  fallback_only INTEGER NOT NULL DEFAULT 0,        -- 1: no bridge, or its self-test reported a mismatch
  mode_scope   TEXT,                               -- 'links' | 'all'; NULL without a bridge
  installed_at INTEGER NOT NULL,
  activated_at INTEGER,                            -- NULL: never active. Rises with each change of the active pack
  test_result  TEXT,                               -- 'passed' | 'failed' | 'unclear'; NULL: never tested
  tested_at    INTEGER,
  accepted_after INTEGER                           -- untested packs: release time of the newest listed pack when the user accepted it
);

-- The engine manifest that was accepted last, as it was signed (12). One row, so that the
-- list and its number cannot disagree. No reset of the settings touches it.
CREATE TABLE engine_manifest (
  only_row     INTEGER PRIMARY KEY CHECK (only_row = 1),
  signed       BLOB    NOT NULL,                   -- the signature, an empty line and the JSON
  sequence     INTEGER NOT NULL,
  signed_by    TEXT    NOT NULL,                   -- 'current' | 'spare'
  accepted_at  INTEGER NOT NULL
);

CREATE TABLE engine_health (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  at           INTEGER NOT NULL,
  op           TEXT NOT NULL, pack_id TEXT NOT NULL, mode TEXT NOT NULL,
  outcome      TEXT NOT NULL,                      -- 'ok' or an error code
  show_key     TEXT,                               -- hashed show identity, or a search's query: tells shows apart without naming them
  duration_ms  INTEGER NOT NULL
);                                                 -- trimmed to the newest 500 rows

CREATE TABLE images (
  key          TEXT PRIMARY KEY,                   -- 'cover:<id>:large', 'cover:<id>:extra_large', 'banner:<id>'
  url          TEXT NOT NULL,
  file         TEXT NOT NULL,                      -- relative path in the image cache
  bytes        INTEGER NOT NULL,
  fetched_at   INTEGER NOT NULL, last_used_at INTEGER NOT NULL
);

CREATE TABLE recent_searches (
  query        TEXT PRIMARY KEY,
  used_at      INTEGER NOT NULL
);                                                 -- newest 20 kept

CREATE TABLE settings (
  key          TEXT PRIMARY KEY,
  value        TEXT NOT NULL                       -- JSON
);
```

### Rules the schema cannot express

- **Progress count.** `library_entries.progress` is the number trackers show: the highest
  whole-numbered episode N such that the user has watched it, counted the way the tracker
  counts (episode numbers, not rows). Fractional episodes (`12.5`) never change
  `progress`. When an episode is marked watched and its integer value is `progress + 1`,
  progress rises, and goes on over the episodes after it that are watched already; watching
  episode 9 when progress is 3 does not jump progress to 9, but
  the show page offers "Mark 4–8 as watched too?". Until the app is closed, the offer leaves
  out the episodes it was declined for and those the user has marked as not watched. Where one
  it leaves out lies between two it names, it asks by number ("Mark 4 earlier episodes as
  watched too?") and not by range. A new
  entry counts the marks from before it. Taking a mark away lowers progress only when it is the mark of episode `progress`
  itself: a gap below stays, as on a tracker. Progress then falls over every episode that has
  a row without a mark; one without any row stops it, because a tracker may have counted it.
  Taking a mark away also sets the episode's position to 0.
- **Automatic status changes** on watched, also for an episode that was marked before: no
  entry → create with `watching` and
  `started_on = today` (only if `library.auto_add` is on, default on); `planning` or
  `paused` → `watching`, where a `planning` entry without a start date gets today's; progress
  rises to `episodes_total` for a `FINISHED` show →
  `completed` with `finished_on = today` (only if `library.auto_complete` is on, and only by a
  whole-numbered episode that was not marked before: playing an old one again does not finish
  a show today). `dropped` is
  never changed automatically. A finished show that the user put back to `watching` stays
  there, because its progress no longer rises. "Today" is the user's local date. The mark and
  the entry are written in one transaction.
- **Continue watching** (Home rail and featured show) is derived, not stored: for each show with any
  `watch_progress` row updated in the last `library.continue_days` days, the target is the in-progress
  episode if one exists, else the first unwatched episode after the last watched one
  according to `source_episodes` (the list of the mode that was watched, if there is one; a
  mark set by hand has no mode, so the newest watched row that has one says it).
  "Last watched" goes by time. An episode is in progress when it has a position, no watched
  mark, and either comes after the last watched episode or was played since: one that was left
  for a later one is not. Shows whose last watched episode is the last available
  one are listed after the others with their next airing time, and shows with status
  `completed` or `dropped` are left out. So is a `FINISHED` show whose last episode was
  watched, and a show in `continue_hidden` until it has progress newer than `hidden_at`.
  The target is **new** when it aired after the last watched episode was finished: its air
  time is worked out from `next_airing_at` and `next_airing_episode`, one episode a week,
  for whole numbers only.
  A source list can be older than what has aired. When it has nothing after the last watched
  episode, and the stored airing data (or a `FINISHED` show's episode count) shows that the
  next whole-numbered one is out, that episode is the target, marked as not listed: its card
  opens the show page, which asks the source. Otherwise the show waits, and names a coming
  airing only when it is that very episode.
  The card plays a started episode in its own mode, whatever the show page's switch says. Else
  it plays in the switched mode, else in the one that was watched.
- **The watchlist's next episode** is the Continue watching target, without its age limit
  and its hiding. A show of which nothing is watched or started gives the first listed
  episode after `library_entries.progress`, else the next number if that one is out. It is
  offered only when the source list has it. "Last watched" is the newest `updated_at` of a
  `watch_progress` row that is watched or has a position.
- **The history is read in pages** by `(started_at, id)`, newest first: a row that arrives
  or goes while the list is open neither skips another nor repeats one.
- **`library_entries.updated_at`** moves only when something of the entry really changes,
  since it is what sync compares.
- **Changing a show's ID** (a corrected match, [08](08-metadata-and-trackers.md#matching-a-source-result-to-anilist))
  moves its rows in one transaction ([G56](17-decisions.md)), but only if they came with the
  guess ([G57](17-decisions.md)). A row came with it when it is not older than
  `source_refs.updated_at`; a sitting counts from its end. The new ID keeps that time only if it
  had nothing of its own, and has the time of the move otherwise: its rows then count as older,
  and stay with it when the user changes the match again. Nothing moves from an ID under
  which an import has brought rows: the file names that show by its ID, so dates cannot tell
  what came with the guess, and the rows that did come with it stay as well. An import that
  brings nothing new, such as one's own export, says nothing. When both IDs have a row:

  | Table | What stays |
  |---|---|
  | `watch_progress` | Per episode, the position with the newest `updated_at`. Watched under either ID is watched, since the earlier time |
  | `history_events` | Every row |
  | `source_refs` | Per provider, the address with `manual = 1`, else the newest |
  | `source_episodes` | The lists of the address that stays |
  | `library_entries` | The status of the newest `updated_at`, but `completed` or `dropped` under the new ID survives a `watching` from the old one; the higher progress and rewatch count; the earlier start date; both notes; anything else from the newest that has it. Counts as a local change |
  | `continue_hidden` | The later time |
  | `downloads` | Every job moves. Of two for the same episode and version the queue then cancels the one that is less far along ([06](06-downloads.md#the-queue)) |
  | `download_files` | The file that is there, else the newer row. No file is renamed or deleted |

  Whether the show is completed is judged again by the new ID's episodes, also when only the
  old ID had an entry. One that was completed when it reached the old show's last episode goes
  back to `watching` if the new show has more or is not over. One whose progress is all of the
  new show becomes `completed`, on the day the last mark was set, if `library.auto_complete` is
  on. A status the user chose stays: `completed` before the last episode, or `watching` after
  it. While AniList has not described the new show, nothing is judged, so its row in `shows` is
  stored first where possible.

  `shows` and `images` do not move: they describe an AniList ID, not what the user did. A
  table added later with an `anilist_id` needs its own row here; a test fails without its step.
- **Deleting a show from the library** removes `library_entries`. If the user ticks "also
  remove from trackers", a tracker delete is queued and the `tracker_links` row goes when
  it succeeds. If not, each `tracker_links` row for the show is kept with
  `local_removed = 1`, so the next pull does not bring the show back
  ([08](08-metadata-and-trackers.md#sync)). Adding the show again clears the flag.
  Progress rows are kept unless the user also chooses "forget progress".
- **Shows without an AniList ID** have no rows anywhere except `unmatched_shows`. Nothing
  is recorded for them until they are identified
  ([08](08-metadata-and-trackers.md#shows-that-are-not-identified-yet)).
- **Clearing history** (`history_clear`) scopes: `events` (History screen only),
  `progress` (that, and resume positions and watched marks; the user is warned that trackers
  keep their own record), `searches`, `all`. None of them touches `library_entries`. An episode
  that plays meanwhile and counts as watched is marked again at its next save, also after
  "forget progress" on its show. That mark keeps a watchlist entry in step and never creates
  one, so a show that was removed stays removed; an episode watched later adds it as usual
  ([05](05-player.md)).

## Settings storage

The registry in `crates/storage` holds the type, default and limits of every key. Settings
are rows in `settings`, keyed by the dotted names in
[09-settings.md](09-settings.md), values as JSON. A missing row means the default. So does a
stored value that is not valid; the row stays and a warning is logged. The
host keeps a typed in-memory copy and emits nothing on change; the frontend refetches
through the query cache after `settings_set`.

## Secrets

Tracker access and refresh tokens are stored through the `keyring` crate: Secret Service
(GNOME Keyring, KWallet) on Linux, Credential Manager on Windows, Keychain on macOS.
Service name `dev.moonreel.client`, account `tracker:<name>`, value a JSON object
`{access, refresh, expires_at}`.

If the keychain is unavailable (no Secret Service running, as can happen in Steam Deck's
Gaming Mode), Moonreel writes `secrets.json` in the data folder with file mode 0600 and
shows a one-time notice in the tracker settings ("Tokens are stored in a file on this
device because no system keychain is available"). On the next start with a keychain
present, the file's contents move into the keychain and the file is deleted
([G17](17-decisions.md)).

Tokens never appear in the database, logs, events or diagnostics.

## Caches and their limits

| Cache | Lifetime | Limit | Eviction |
|---|---|---|---|
| `shows` list-level rows | 24 h before a background refresh | none | At start: rows that are not in the library, history or downloads and that AniList last answered about, on the show page or in a list, more than 90 days ago are deleted, rows that hold a flag among them. Stubs stay |
| `shows` full detail | 6 h for `RELEASING`, 7 days otherwise | | |
| AniList's answers for the titles of a search | 10 min, in memory | none | |
| Home rails | 1 h (trending), 6 h (season); a new season is out of date at once | | `catalog.home_cache` in `settings`: the show IDs of each list and when it was fetched |
| Images | No expiry | `storage.image_cache_mb` (in MiB), default 500; no single picture over 8 MiB | Least recently used. At start, pictures that no row names are deleted |
| `skip_times` | 30 days when segments were found, 24 h when none | | |
| `source_episodes` | 30 min fresh, shown stale while refreshing | | |

A stub is a `shows` row with `fetched_at = 0`. Its source title is in `title_romaji`, which
AniList's answer replaces; `source_refs.source_title` keeps the source's own title, until the
source says that it was another show's.
Until then a stub is no show of AniList's: the show page and the Home lists pass over it.

These lifetimes are also how Moonreel honours AniList's "no mass collection" rule: it
stores only what the user has looked at.

## Import and export

### ani-cli history ([G7](17-decisions.md))

From Settings → Library, and in the first-run setup, Moonreel reads the
history file that ani-cli would use: `ani-hsts` in `$ANI_CLI_HIST_DIR`, else in
`${XDG_STATE_HOME:-$HOME/.local/state}/ani-cli` (on Windows: under the Git Bash home,
which is `%USERPROFILE%`). A relative folder is ignored. Each line is
`<episode>\tal:<AniList id>\t<title>`, the last episode played of one show, and the lines
are in the order in which the shows were played. A file over 16 MiB is not read.

Nothing is imported silently: the preview runs the import and gives it up, so that it
counts exactly what the import then does, and names every line that cannot be taken with
the reason:

| Reason | Line |
|---|---|
| Another source | The second field is not `al:<number above 0>`. `al:<number>:…` is accepted, as ani-cli reads it |
| Episode | The first field is not a whole number up to 10 000, or such a number with a fraction |
| Cannot be read | Fewer than three tab-separated fields |

For the lines that can be taken, several of one show count once: the highest episode, the
latest title and the latest place in the order.

- Every whole episode from 1 to `<episode>` is marked watched, without history events; an
  episode between two numbers is marked as written. A mark that is there keeps its time,
  and a position is left alone.
- The file has an order but no times: the last line gets the file's time of change (not
  later than now), each line before it a second less.
- A show on no list gets a `watching` entry. One that is on a list keeps its status,
  except that `planning` becomes `watching` when its count rises; its entry is written
  only if the count rises.
- The line's title names the show until AniList has described it.

**Write-back** (`library.anicli_writeback`, default off): after an episode is marked
watched, by playing it or by hand, Moonreel rewrites `ani-hsts` so that `ani-cli -c` in a
terminal continues from the same place. It drops the lines with the same AniList ID and
appends `<episode>\tal:<id>\t<title>`, keeping every other line byte for byte, and creates
the file if there is none. The title is the source's own, else the show's; with neither,
nothing is written. The new file is written beside the old one and renamed over it, after
following a symbolic link, so that a link stays a link. A failure is logged and never
fails the mark. Taking a mark back writes nothing.

Playing writes what was played, also an earlier episode, as ani-cli does. A mark set by
hand plays nothing, so it leaves the file alone when a line of the show already names that
episode or a higher one (fractions included).

### Moonreel's own export

`library_export` writes one JSON file, to a temporary file first, so that a failed export
never replaces a good one:

```json
{
  "format": "moonreel-library",
  "version": 1,
  "exported_at": "2026-12-25T18:00:00Z",
  "entries":  [ { "anilist_id": 154587, "mal_id": 52991, "title": "Sousou no Frieren",
                  "status": "watching", "progress": 12, "score": 85,
                  "started_on": "2026-10-03", "finished_on": null, "rewatches": 0,
                  "notes": null, "added_at": 1759500000, "updated_at": 1766600000 } ],
  "shows":    [ { "anilist_id": 21, "mal_id": 21, "title": "One Piece" } ],
  "progress": [ { "anilist_id": 154587, "episode": "13", "position_s": 734.2,
                  "duration_s": 1420.0, "watched": false, "watched_at": null, "mode": "sub",
                  "updated_at": 1766685600 } ],
  "history":  [ { "anilist_id": 154587, "episode": "12", "started_at": 1766600000,
                  "ended_at": 1766601400, "seconds_watched": 1390, "backend": "mpv",
                  "was_local": false, "mode": "sub" } ],
  "hidden":   [ { "anilist_id": 21, "hidden_at": 1766690000 } ]
}
```

`shows` names the shows that have rows but are on no list, and `hidden` lists the shows
removed from Continue watching. Settings, tokens, downloads, the choice of source and
caches are not part of the export. A list that is left out is empty, and so is a field
that may be null; a sitting from before the version was kept has `"mode": null`.

`library_import` checks the whole file before it writes anything, and writes in one
transaction. It refuses a file from a newer `version` (`library.import_newer`), and as
`library.import_invalid` one that is not this format, is over 64 MiB, or holds a value
that is not possible: an ID of 0, a score over 100, more than 100 000 episodes, a day that
is not in the calendar, a negative time, an over-long title, note or episode number.

The import only adds. Importing the same file twice changes nothing the second time, and
`updated_at` moves only for a real change.

| What | Both sides have it |
|---|---|
| Status | The file's, if its count is higher, but `completed` or `dropped` here is not undone by `watching` there. At an equal count, `completed` or `dropped` in the file only over an entry that is still as the ani-cli import made it: `watching`, not changed since it was added, and with no score, days, notes or rewatches. A second ani-cli import that raises the count changes the entry, and from then on the order of the two imports matters again. Otherwise the one here |
| Count, rewatches | The higher |
| Score, finishing day | The one here; the file's where there is none |
| Starting day, day added | The earlier. An older day added alone does not move `updated_at` |
| Notes | Both, as separate paragraphs, unless one already holds the other |
| Position, length, version of an episode | Those of the row changed last; a tie keeps the ones here. A length or version that is missing is filled |
| Watched mark | Never taken back; the earlier time of watching |
| History | A sitting with the same show, episode and start is here already and stays. A player the file does not name, or one that is not known, is stored as `unknown` |
| Removed from Continue watching | The later time |
| Title, MyAnimeList ID | What AniList has said here, else what was here, else the file's |

A show that is new to the lists keeps the count of the file (at a rewatch there are marks
beyond it). One that is already on a list has its count advanced by the marks that
arrive, and `planning` becomes `watching` with it.

A time in the file that has not come yet is from a clock that runs ahead. A new entry,
mark, position or removal with one is dated now, and a position or removal that is here
does not give way to it. A sitting keeps its time, which is part of what names it.

After either import, what AniList knows of the new shows is fetched in pages of 50 IDs, at
background priority. A failure, being offline included, does not fail the import. One task does
this fetching, for every show the library or a download names that AniList has not described: at
the start (once the notice of the first run is accepted), after an import, and at the first answer
AniList gives after a request that failed, whatever the request was and however it failed. It keeps
to what [08](08-metadata-and-trackers.md#what-is-fetched) says of flagged and unknown IDs.

## Reset and uninstall

Settings → Advanced offers four actions, each behind a confirmation that names what goes.
The uninstallers remove the program only; the data folder's location is documented in the
README.

| Action | Removes | Stays |
|---|---|---|
| Clear image cache | Every `images` row and its file | |
| Clear metadata cache | `shows` rows that the library, history, progress and downloads do not refer to, whatever their age; `catalog.home_cache`; `source_episodes`; `skip_times` | The rows of the library, history and downloads, the addresses of shows (`source_refs`), unmatched shows, recent searches |
| Reset all settings | Every setting with a control, the held engine version (`engine.pinned_pack`) among them | Internal keys, so the setup does not come back |
| Delete all Moonreel data | The data, cache and log folders, the window-state file and the configuration folder once empty, the folder of the players' sockets, unfinished downloads | The download folder with its files, files the user saved, the trash, ani-cli's history, the program |

**Delete all** first makes sure that the data folder is one it may empty and can write into,
and only then cancels every unfinished download through the queue, which removes its job
folder. A database of a newer version, and an app whose services did not
start, have no queue to tell: the job folders are deleted as its rows name them, each only if
its record says it is of that job and no program holds it. Then it writes
`delete-all.pending` into the data folder and ends the app. After the event
loop has ended, and with it the windows, the files go and the marker last. A marker that is
found at a start means the deletion was cut off or a file would not go: it is finished
before any folder is made or anything opened, and the marker goes whether or not every file
did, so that a later start cannot delete what has been made since. A marker that cannot be
read deletes nothing. The marker is locked while the files go, so that a start in the
meantime waits and does not run beside it.

The guard (`moonreel_storage::DeleteAll`):

1. Targets come from `AppPaths` alone. A setting, a row, the marker or the page can only
   protect a folder.
2. A folder is emptied only if it is absolute, is neither the whole disk nor the home folder
   or above it, and is named as the system names Moonreel's (the bundle identifier, and
   `moonreel` for the sockets). A run for testing has its own one folder instead, and
   touches neither the configuration nor the socket folder of the system.
3. An entry that is or holds the download folder, the temporary folder or a folder with a
   downloaded file is left.
4. Links are never followed.
5. A folder that may hold what is not Moonreel's loses only what has the shape of what
   Moonreel writes there, and a folder inside it only once it is empty. That is so for one
   that a folder of rule 3 is or holds, for one that is itself a link (the link stays), and
   always for the folder of the sockets:

   | Folder | What goes |
   |---|---|
   | Data | The files whose name starts with `moonreel.db`; of a pack in `engine/packs` that has a readable `pack.json` or is still being made, its three files; in `tools`, a copy that Moonreel installed, known by its record, and a folder that one was being made in; in `logs`, the log files, whose names start with `moonreel.log.` |
   | Cache | In `images`, the files named by the hash of an address and what is left of one being written; the sockets; `moonreel-scratch` |
   | Logs, where the system has a place of its own for them | The log files |
   | Sockets | The sockets that have the name of a player's, and then the folder if empty |

The start, "Clear image cache" and "Remove" on the Tools page delete by the same shapes, in
every folder: a picture or a copy of a tool goes only if it is named or recorded as Moonreel's
(`moonreel_common::picture`, `moonreel_common::tool`). What the engine leaves in its scratch
folder has no shape, so that folder has a name that nothing else would give one; a folder named
`scratch` is left alone.

`secrets.json` is left in such a folder, since nothing writes it yet. Whoever adds the writing
gives the file a mark to know it by, and this rule then takes the file that has it.

A file saved through a dialog must not lie in a folder that Moonreel uses for its own files, the
data, cache, log and configuration folders, also everywhere below what such a link leads to,
where "Delete all" would leave most files: the library export and the diagnostics bundle are
refused there (`app.export_in_own_folder`).
