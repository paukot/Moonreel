# 7. Data and storage

What Moonreel keeps on disk, in which shape, for how long, and how it is removed. The
user's media folders are not part of it: Moonreel reads them and writes nothing there
([04](04-local-library.md#core-invariants)).

## Where things live

Paths come from Tauri's path API with the bundle identifier `dev.moonreel.client`
([D1](17-decisions.md)).

| Kind | Folder |
|---|---|
| Data | `~/.local/share/dev.moonreel.client/` |
| Cache | `~/.cache/dev.moonreel.client/` |
| Logs | `<data>/logs/` |
| Configuration | `~/.config/dev.moonreel.client/` |

```
<data>/
  moonreel.db                    SQLite database (WAL mode), with SQLite's -wal and -shm files
  moonreel.db.bak-<version>      copy made before a migration, the newest two kept
  moonreel.db.damaged-<time>     copy of a damaged database, made before it is replaced
  tracker-tokens.json            tracker tokens where no keychain took them (0600)
  delete-all.pending             only while "Delete all data" is under way
  logs/moonreel.log.<date>       one file per day, the newest seven kept
  WebKitCache/, storage/, …      what the WebView keeps for itself
<cache>/
  images/<2 hex>/<sha256>        pictures of AniList, frames of local videos, and the narrower
                                 ones made of them
  moonreel-scratch/              working folder for the version checks of players
  sockets/                       player sockets, only where there is no runtime folder
```

Moonreel makes the data, cache and log folders at start and nothing else. It sets a file
mode in two places only: `0600` on `tracker-tokens.json` and `0700` on the folder of the
sockets. There is no download folder.

Nothing is written outside these folders, with three exceptions:

- the window-state file of `tauri-plugin-window-state` ([19](19-stack.md#rust)), which the
  plugin keeps in the configuration folder as `.window-state.json`;
- files saved through an OS dialog the user confirmed (library export, diagnostics), which
  may not lie in a folder of Moonreel's own ([Reset and uninstall](#reset-and-uninstall));
- the control socket for an external mpv, `mpv-<pid>-<n>.sock` in
  `$XDG_RUNTIME_DIR/moonreel/`, or in `<cache>/sockets/` where there is no runtime folder
  ([05](05-player.md#starting)).

`engine/` and `tools/` in the data folder belong to version 0.1. Nothing writes them any
more; "Delete all data" still knows their shape and removes them.

**Folders of an older identifier.** A build from before `dev.moonreel.client` kept its files
under `dev.moonreel.app`, and nothing moves them. With Moonreel not running, rename the
three folders (under `$XDG_DATA_HOME`, `$XDG_CONFIG_HOME` and `$XDG_CACHE_HOME` where those
are set):

```sh
mv -T ~/.local/share/dev.moonreel.app ~/.local/share/dev.moonreel.client
mv -T ~/.config/dev.moonreel.app ~/.config/dev.moonreel.client
mv -T ~/.cache/dev.moonreel.app ~/.cache/dev.moonreel.client
```

Where both names exist, Moonreel reads only the new one. It neither merges nor removes the
old one, and "Delete all data" leaves it too. With `-T`, `mv` refuses a new folder that holds
anything, where it would put the old one inside it: move the new one out of the way first.

## Database

SQLite through `sqlx` ([D15](17-decisions.md)), with the SQLite library compiled in:
`journal_mode = WAL`, `foreign_keys = ON`, `synchronous = NORMAL`, a busy timeout of 5 s.
Writes go through a pool of one connection and reads through a read-only pool of four. At
exit the readers close first and the writer last, so that the write-ahead log is folded
into the file. Queries use sqlx's runtime functions (`query`, `query_as`, `query_scalar`),
not its compile-time macros, so building needs no database ([19](19-stack.md#rust)).

### Migrations

- Numbered SQL files `crates/storage/migrations/NNNN_name.sql`, applied in order inside
  one transaction each; the current number is stored in `PRAGMA user_version`. A small
  runner in `crates/storage` does this; sqlx's own migrator, which keeps a table of its
  own, is not used ([G50](17-decisions.md)). There are 14 files, so a current database has
  version 14.
- Once per run, before the first migration that is due, and only for a database that
  exists already, the runner writes a copy with `VACUUM INTO`, which gives one consistent
  file whatever the state of the write-ahead log. The target is the full path
  `<data>/moonreel.db.bak-<old version>`, because SQLite resolves a bare file name against
  the working directory. It runs outside any transaction, writes to a `.tmp` name first and
  is then renamed, so a copy left by a failed attempt is replaced. The two copies with the
  highest version are kept.
- A migration cannot switch `PRAGMA foreign_keys` (SQLite ignores it inside a
  transaction). One that rebuilds a table is marked so that the runner switches it off
  before the transaction, runs `PRAGMA foreign_key_check` before the commit, and switches
  it on again. None of the 14 is marked.
- A migration that has been released is never edited. A change is a new file.

### When the database cannot be opened

The window opens in every case. The page learns the failure from the bootstrap answer and
shows a screen for it ([10](10-errors-and-recovery.md#damaged-data)).

| Case | What happens | Code |
|---|---|---|
| The file has a version above 14 | It is opened read-only and not touched: nothing is migrated or copied. Settings are read; every write is refused | `storage.newer_schema` |
| A migration fails | Its transaction is not committed and the data stays as it was. The parameter `backup` names the copy, where one was made | `storage.migration_failed` |
| SQLite reports a damaged file or one that is no database | Settings are the defaults. "Restore backup" and "Start fresh" are offered | `storage.corrupt` |
| Any other database or file error | Settings are the defaults. The error can be retried | `storage.io` |

"Restore backup" and "Start fresh" work only after `storage.corrupt`, and the app starts
again after either. Both first copy the damaged file, with its `-wal`, `-shm` and
`-journal` files, to `moonreel.db.damaged-<Unix seconds>`. "Restore backup" then puts the
copy with the highest version that this build knows in its place, by way of
`moonreel.db.restore.tmp`; the copy itself stays. "Start fresh" removes the file, and the
next start makes a new database. Nothing removes a `.damaged-` copy except "Delete all
data".

## Schema

The schema as the 24 migrations leave it: 27 tables. Columns that a later migration
added stand last in their table. Times are UTC in whole Unix seconds unless noted, a
truth value is `0` or `1`, and a JSON column holds UTF-8 JSON text. Only three foreign keys
exist, two in the local library and one of the collections; no table refers to `shows`.

Migration 14 dropped five tables of version 0.1: `engine_packs`, `engine_manifest`,
`engine_health`, `downloads` and `download_files`. It touches no file on disk.
Migration 15 added three indexes for the lists, and gave each show one cover in `images`
where there were two.

### Catalog

```sql
-- One row per AniList entry Moonreel has seen.
CREATE TABLE shows (
  anilist_id      INTEGER PRIMARY KEY,
  mal_id          INTEGER,                         -- needed for skip times and for MyAnimeList
  kitsu_id        INTEGER,                         -- neither read nor written
  title_romaji    TEXT,                            -- a stub keeps its one known title here
  title_english   TEXT,
  title_native    TEXT,
  synonyms        TEXT NOT NULL DEFAULT '[]',      -- JSON array of text
  format          TEXT,                            -- TV, MOVIE, OVA, ONA, SPECIAL, TV_SHORT
  status          TEXT,                            -- FINISHED, RELEASING, NOT_YET_RELEASED, CANCELLED, HIATUS
  episodes_total  INTEGER,
  duration_min    INTEGER,
  season          TEXT, season_year INTEGER,
  start_date      TEXT, end_date TEXT,             -- ISO dates; may be a year, or a year and a month
  genres          TEXT NOT NULL DEFAULT '[]',      -- JSON array of text
  score           INTEGER,                         -- AniList averageScore, 0-100
  synopsis        TEXT,                            -- plain text, HTML stripped
  cover_url       TEXT, cover_color TEXT, banner_url TEXT,
  next_airing_episode INTEGER, next_airing_at INTEGER,
  relations       TEXT NOT NULL DEFAULT '[]',      -- JSON: [{anilist_id, relation, title_romaji, title_english, format}]
  is_adult        INTEGER NOT NULL DEFAULT 0,
  fetched_at      INTEGER NOT NULL DEFAULT 0,      -- when AniList last filled the row; 0 = never (a stub)
  detail_level    INTEGER NOT NULL DEFAULT 0,      -- 0 = list fields only, 3 = all fields of the show page
  cover_url_extra_large TEXT,
  seen_at         INTEGER NOT NULL DEFAULT 0,      -- AniList's last answer about the show, a list included
  detail_extra_json TEXT                           -- JSON object, see below
);
CREATE INDEX shows_mal ON shows(mal_id);
CREATE INDEX shows_flagged ON shows(anilist_id) WHERE is_adult;

-- Episode titles, synopses and air dates from Kitsu.
CREATE TABLE episode_metadata (
  anilist_id     INTEGER NOT NULL,
  episode_number TEXT    NOT NULL,
  title          TEXT,
  synopsis       TEXT,
  airdate        TEXT,                             -- as Kitsu gives it
  fetched_at     INTEGER NOT NULL,
  PRIMARY KEY (anilist_id, episode_number)
);

-- Bookkeeping of the files in the image cache.
CREATE TABLE catalog_answers (
  key          TEXT PRIMARY KEY,
  value        TEXT    NOT NULL,                   -- JSON: {about, shows: [{id, airing}]}
  fetched_at   INTEGER NOT NULL
);

CREATE TABLE images (
  key          TEXT PRIMARY KEY,                   -- 'cover:<id>', 'banner:<id>', 'asset:<sha256>', 'frame:<file id>'; one made of it ends in ':<width>'
  url          TEXT NOT NULL,
  file         TEXT NOT NULL,                      -- relative path in the image cache, with '/'
  bytes        INTEGER NOT NULL,
  fetched_at   INTEGER NOT NULL, last_used_at INTEGER NOT NULL
);

-- Opening, ending and recap segments from AniSkip.
CREATE TABLE skip_times (
  mal_id       INTEGER NOT NULL,
  episode      TEXT    NOT NULL,
  segments     TEXT    NOT NULL,                   -- JSON: [{kind, start, end, episode_length}]
  fetched_at   INTEGER NOT NULL,
  PRIMARY KEY (mal_id, episode)
);
```

- **`detail_level`.** The value 1 is never written, and 2 was all fields before rankings,
  statistics, links and reviews were among them: such a row counts as out of date. A list
  answer keeps the level, and does not renew `fetched_at` of a row that has the fields of the
  show page. It writes the start of the synopsis and the main studio only where the row has
  no fields of the show page yet.
- **`detail_extra_json`** holds `studios`, `producers`, `source`, `popularity`,
  `favourites`, `hashtag`, `trailer {id, site}`, `tags [{name, rank, is_spoiler}]`,
  `characters [{id, name, role, image_url, va_id, va_name, va_lang, va_image_url}]`,
  `staff [{id, name, role, image_url}]`, `recommendations [{anilist_id, title_romaji,
  title_english, format, episodes_total, score, cover_color, cover_url, rating}]`,
  `episode_titles [{episode, title}]`, `rankings [{rank, kind, format, year, season,
  all_time}]`, `score_distribution [{score, amount}]`, `status_distribution [{status,
  amount}]`, `external_links [{site, url, kind, language}]` and `reviews [{id, summary,
  score, rating, votes, author}]`. A studio or producer is `{id, name}`; one stored before
  the number was asked for is its name alone, and is still read.
- **`catalog_answers`** keeps answers of AniList that are not about one show, under a key such
  as `row:trending` or `discover:<hash of the filters>`: the IDs of the shows in them, and
  what else they said. A search text is part of the hash only. What AniList says of the account
  itself is under `account:anilist:…`, and goes with the account when it is disconnected.
- **A stub** is a row with `fetched_at = 0`: an import has named the show and AniList has
  not described it yet. The show page and the rows of Home pass over it.
- **A flagged show.** When AniList marks a show as adult, its row is replaced by one that
  holds only the ID, `is_adult = 1` and `seen_at`; the MyAnimeList ID and one title stay
  only where the watchlist, a position or the history names the show
  ([G9](17-decisions.md)).
- `skip_times.segments` has `kind` in `op`, `ed`, `recap`, `mixed_op`, `mixed_ed`.
- A JSON list that cannot be read counts as empty, and a stored `segments` text that
  cannot be read counts as not stored.

### What was watched, and the lists

```sql
-- Resume position and watched mark of each episode.
CREATE TABLE watch_progress (
  anilist_id   INTEGER NOT NULL,
  episode      TEXT    NOT NULL,                   -- '7', '12.5'
  episode_sort REAL    NOT NULL,
  position_s   REAL    NOT NULL DEFAULT 0,
  duration_s   REAL,
  watched      INTEGER NOT NULL DEFAULT 0,
  watched_at   INTEGER,
  mode         TEXT,                               -- 'sub' | 'dub'; NULL for a mark set by hand
  updated_at   INTEGER NOT NULL,
  PRIMARY KEY (anilist_id, episode)
);
CREATE INDEX watch_progress_recent ON watch_progress(updated_at DESC);
CREATE INDEX watch_progress_show ON watch_progress(anilist_id, updated_at);

-- One row per sitting, written when the sitting ends.
CREATE TABLE history_events (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  anilist_id   INTEGER NOT NULL,
  episode      TEXT    NOT NULL,
  started_at   INTEGER NOT NULL,
  ended_at     INTEGER,
  seconds_watched REAL NOT NULL DEFAULT 0,
  backend      TEXT    NOT NULL,                   -- embedded, mpv, vlc, syncplay, custom; unknown for an imported sitting
  was_local    INTEGER NOT NULL DEFAULT 0,
  mode         TEXT
);
CREATE INDEX history_events_time ON history_events(started_at DESC);

-- The watchlist.
CREATE TABLE library_entries (
  anilist_id   INTEGER PRIMARY KEY,
  status       TEXT    NOT NULL,                   -- watching | planning | completed | rewatching | paused | dropped
  progress     INTEGER NOT NULL DEFAULT 0,         -- count of episodes watched, as trackers define it
  score        INTEGER,                            -- 0-100, NULL = unscored
  started_on   TEXT, finished_on TEXT,             -- YYYY-MM-DD
  rewatches    INTEGER NOT NULL DEFAULT 0,
  notes        TEXT,
  created_at   INTEGER NOT NULL,
  updated_at   INTEGER NOT NULL,                   -- last change made here; drives sync
  private      INTEGER NOT NULL DEFAULT 0,         -- only the user sees it on AniList
  hidden_from_status_lists INTEGER NOT NULL DEFAULT 0, -- on AniList it shows only in custom lists
  priority     INTEGER NOT NULL DEFAULT 0,         -- 0-2
  tags         TEXT    NOT NULL DEFAULT '[]'       -- JSON: names, sorted
);
CREATE INDEX library_entries_status ON library_entries(status);

-- The user's own lists. AniList calls them custom lists.
CREATE TABLE collections (
  id           INTEGER PRIMARY KEY,
  name         TEXT    NOT NULL UNIQUE,
  on_anilist   INTEGER NOT NULL DEFAULT 0,         -- 1: the connected account has a list of this name
  created_at   INTEGER NOT NULL
);

-- Only shows that are on a list.
CREATE TABLE collection_entries (
  collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
  anilist_id    INTEGER NOT NULL,
  PRIMARY KEY (collection_id, anilist_id)
) WITHOUT ROWID;
CREATE INDEX collection_entries_show ON collection_entries(anilist_id);

-- How the user plays a show (05, What is kept for a show). NULL: not chosen, so the settings decide.
CREATE TABLE show_playback_prefs (
  anilist_id     INTEGER PRIMARY KEY,
  audio          TEXT,                             -- JSON: "off", or {"track": {lang, title}}
  subtitles      TEXT,                             -- the same
  subtitle_delay REAL,                             -- seconds
  speed          REAL,
  updated_at     INTEGER NOT NULL
);

-- Shows the user removed from Continue watching.
CREATE TABLE continue_hidden (
  anilist_id   INTEGER PRIMARY KEY,
  hidden_at    INTEGER NOT NULL
);

CREATE TABLE recent_searches (
  query        TEXT PRIMARY KEY,
  used_at      INTEGER NOT NULL
);

-- What the bell lists (08, Airing and notifications). `subject` keeps the same thing from being told twice.
CREATE TABLE notifications (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  kind         TEXT    NOT NULL,                   -- aired | new_files | sync_conflict | sign_in_ended | sign_in_ends | app_update
  subject      TEXT    NOT NULL,
  anilist_id   INTEGER,                            -- the show it opens
  notice       TEXT    NOT NULL,                   -- JSON: the kind and the parameters of its text
  created_at   INTEGER NOT NULL,
  read_at      INTEGER,
  UNIQUE (kind, subject)
);

-- One desktop notification per episode.
CREATE TABLE notified_episodes (
  anilist_id   INTEGER NOT NULL,
  episode      TEXT    NOT NULL,                   -- 'airing:<number>'
  notified_at  INTEGER NOT NULL,
  PRIMARY KEY (anilist_id, episode)
);
```

**Episode numbers.** An episode is named by its text, and the text is the key: `1` and
`01` are two rows. `episode_sort` is the text read as a number; text that is no number
sorts last. Only a whole number from 1 counts for the watchlist and for trackers.

### Local library

```sql
-- The folders the user added.
CREATE TABLE library_roots (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  path            TEXT    NOT NULL UNIQUE,
  label           TEXT    NOT NULL,
  enabled         INTEGER NOT NULL DEFAULT 1,
  last_scanned_at INTEGER
);

-- One folder or title group of files, and its AniList match.
CREATE TABLE local_groups (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  root_id         INTEGER NOT NULL REFERENCES library_roots(id) ON DELETE CASCADE,
  rel_path        TEXT    NOT NULL,
  parsed_title    TEXT    NOT NULL,
  parsed_season   INTEGER,
  parsed_part     INTEGER,
  parsed_year     INTEGER,
  inferred_kind   TEXT    NOT NULL,                  -- 'series' | 'movie' | 'ova' | 'special'
  anilist_id      INTEGER,                           -- NULL while unmatched
  match_status    TEXT    NOT NULL DEFAULT 'unmatched', -- 'matched' | 'needs_review' | 'unmatched'
  confidence      REAL,
  manual          INTEGER NOT NULL DEFAULT 0,
  updated_at      INTEGER NOT NULL,
  asked_at        INTEGER,                           -- when AniList last answered what the group is, as its name is read now; NULL: not yet (04)
  UNIQUE (root_id, rel_path)
);
CREATE INDEX local_groups_anilist ON local_groups(anilist_id);
CREATE INDEX local_groups_status ON local_groups(match_status);

-- One video file.
CREATE TABLE local_files (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  group_id        INTEGER NOT NULL REFERENCES local_groups(id) ON DELETE CASCADE,
  anilist_id      INTEGER,
  path            TEXT    NOT NULL UNIQUE,
  size_bytes      INTEGER NOT NULL,
  mtime_unix      INTEGER NOT NULL,
  episode         TEXT,                              -- '1', '13.5', within the show the file is linked to; NULL for a movie or an extra
  file_episode    TEXT,                              -- the number in the file's name, which may run on over the seasons (04)
  episode_sort    REAL    NOT NULL DEFAULT 0,
  kind            TEXT    NOT NULL DEFAULT 'episode', -- 'episode' | 'movie' | 'ova' | 'special' | 'extra'
  variant         TEXT,                              -- 'color', 'v2': several files per episode are allowed (G72)
  sidecar_path    TEXT,
  resolution      TEXT,
  audio_tags      TEXT,
  video_codec     TEXT,
  release_group   TEXT,
  missing         INTEGER NOT NULL DEFAULT 0,
  added_at        INTEGER NOT NULL
);
CREATE INDEX local_files_group ON local_files(group_id);
CREATE INDEX local_files_anilist ON local_files(anilist_id);
```

Removing a folder removes its groups and files through the two foreign keys. How the
tables are filled is in [04](04-local-library.md#pipeline).

### Trackers

```sql
CREATE TABLE tracker_accounts (
  tracker         TEXT PRIMARY KEY,                -- 'anilist' | 'mal'
  username        TEXT NOT NULL,
  user_id         TEXT NOT NULL,
  client_id       TEXT,                            -- the client ID the sign-in used
  status          TEXT NOT NULL DEFAULT 'connected', -- 'connected' | 'needs_auth' | 'client_revoked'
  last_synced_at  INTEGER,
  created_at      INTEGER NOT NULL,
  pulled_through  INTEGER,                         -- the newest change read, in the tracker's own time
  full_pull_at    INTEGER,                         -- when the whole list was read last
  signed_in_until INTEGER,                         -- when the sign-in ends for good, where the service says so
  score_format    TEXT,                            -- hundred | ten_decimal | ten | stars | faces, NULL = not asked yet
  avatar_url      TEXT,
  title_language  TEXT,                            -- 'english' | 'romaji' | 'native', NULL = not known
  unread          INTEGER NOT NULL DEFAULT 0       -- notifications that wait there
);

-- A copy of the favourites of the AniList account.
CREATE TABLE favourites (
  kind       TEXT    NOT NULL,                     -- 'show' | 'character' | 'staff' | 'studio'
  id         INTEGER NOT NULL,                     -- AniList's
  name       TEXT    NOT NULL,
  image_url  TEXT,
  place      INTEGER NOT NULL,                     -- in the order the user gave them there
  PRIMARY KEY (kind, id)
) WITHOUT ROWID;

-- What a tracker held when the show was last brought in step with it.
CREATE TABLE tracker_links (
  tracker                  TEXT NOT NULL,
  anilist_id               INTEGER NOT NULL,
  remote_media_id          TEXT NOT NULL,          -- the service's own ID of the show
  remote_entry_id          TEXT,                   -- the list entry's ID, where the service has one
  remote_status            TEXT NOT NULL,
  remote_progress          INTEGER NOT NULL DEFAULT 0,
  remote_score             INTEGER,
  synced_local_updated_at  INTEGER NOT NULL,       -- library_entries.updated_at at that moment
  local_removed            INTEGER NOT NULL DEFAULT 0, -- removed here: a pull does not bring it back
  remote_details           TEXT,                   -- JSON: the other fields the tracker held then
  PRIMARY KEY (tracker, anilist_id)
);

CREATE TABLE sync_conflicts (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  tracker     TEXT NOT NULL,
  anilist_id  INTEGER NOT NULL,
  kind        TEXT NOT NULL,                       -- 'diverged' | 'remote_deleted'
  local_json  TEXT NOT NULL,
  remote_json TEXT,                                -- NULL when the entry is gone from the tracker
  created_at  INTEGER NOT NULL,
  UNIQUE (tracker, anilist_id)
);
CREATE INDEX idx_sync_conflicts_tracker ON sync_conflicts (tracker);

-- What was changed here and has still to reach a tracker.
CREATE TABLE sync_outbox (
  tracker     TEXT NOT NULL,
  anilist_id  INTEGER NOT NULL,
  action      TEXT NOT NULL,                       -- 'push' | 'delete'
  version     INTEGER NOT NULL DEFAULT 1,          -- goes up with each later change
  due_at      INTEGER,                             -- NULL once it was given up
  attempts    INTEGER NOT NULL DEFAULT 0,
  error       TEXT,                                -- the code of the last failure
  PRIMARY KEY (tracker, anilist_id)
) WITHOUT ROWID;
```

No table holds a token ([Secrets](#secrets)). How the rows are used is in
[08](08-metadata-and-trackers.md#sync).

### Settings

```sql
CREATE TABLE settings (
  key          TEXT PRIMARY KEY,
  value        TEXT NOT NULL                       -- JSON
);
```

### Leftovers of version 0.1

Three tables held how version 0.1 addressed a show at its source. They are still there,
and still read, but nothing fills them: only a database that version 0.1 wrote has rows.

```sql
CREATE TABLE source_refs (
  anilist_id   INTEGER NOT NULL,
  provider     TEXT    NOT NULL,
  kind         TEXT    NOT NULL,                   -- 'bridge' | 'fallback'; written, never read
  token        TEXT,
  query        TEXT, result_index INTEGER, source_title TEXT,
  verified     INTEGER NOT NULL DEFAULT 0,
  confidence   REAL,
  manual       INTEGER NOT NULL DEFAULT 0,         -- set by "Wrong show?"
  updated_at   INTEGER NOT NULL,
  needs_check  INTEGER NOT NULL DEFAULT 0,
  imported     INTEGER NOT NULL DEFAULT 0,         -- an import has brought rows under this ID
  PRIMARY KEY (anilist_id, provider)
);

CREATE TABLE source_episodes (
  anilist_id   INTEGER NOT NULL,
  provider     TEXT    NOT NULL,
  mode         TEXT    NOT NULL,                   -- 'any' | 'sub' | 'dub'
  episodes     TEXT    NOT NULL,                   -- JSON array of episode texts, in order
  fetched_at   INTEGER NOT NULL,
  PRIMARY KEY (anilist_id, provider, mode)
);

CREATE TABLE unmatched_shows (
  local_id     INTEGER PRIMARY KEY AUTOINCREMENT,
  provider     TEXT NOT NULL, query TEXT NOT NULL, result_index INTEGER NOT NULL,
  source_title TEXT NOT NULL,
  created_at   INTEGER NOT NULL
);
```

| Table | Still read by | Still written by |
|---|---|---|
| `source_refs` | The show page (a title of last resort), "Wrong show?" ([08](08-metadata-and-trackers.md#wrong-show)), the export (a title of last resort), the diagnostics bundle (words to scrub) | "Wrong show?", which moves or marks a row that exists; an import, which sets `imported` |
| `source_episodes` | Continue watching, as a list of episodes | Nothing |
| `unmatched_shows` | The diagnostics bundle | Nothing. Old rows are never removed |

Other columns without a use: `shows.kitsu_id` is neither read nor written;
`images.fetched_at` and `notified_episodes.notified_at` are written and never read.

## Rules the schema cannot express

- **Positions and marks.** A position is saved every 5 s while an episode plays; a save
  never touches the watched mark. A mark that is set twice keeps its first time. Taking a
  mark away also sets the episode's position to 0. When the player sets a mark is in
  [05](05-player.md#resume-watched-and-next-the-rules).
- **Progress count.** `library_entries.progress` is the number trackers show: the highest
  whole-numbered episode N such that the user has watched it, counted the way the tracker
  counts (episode numbers, not rows). Fractional episodes (`12.5`) never change
  `progress`. When an episode is marked watched and its integer value is `progress + 1`,
  progress rises, and goes on over the episodes after it that are watched already; watching
  episode 9 when progress is 3 does not jump progress to 9, but the show page offers "Mark
  4–8 as watched too?". Until the app is closed, the offer leaves out the episodes it was
  declined for and those the user has marked as not watched. Where one it leaves out lies
  between two it names, it asks by number ("Mark 4 earlier episodes as watched too?") and
  not by range. A new entry counts the marks from before it. Taking a mark away lowers
  progress only when it is the mark of episode `progress` itself: a gap below stays, as on
  a tracker. Progress then falls over every episode that has a row without a mark; one
  without any row stops it, because a tracker may have counted it.
- **Automatic status changes** on watched, also for an episode that was marked before: no
  entry → create with `watching` and `started_on = today` (only if `library.auto_add` is
  on, default on); `planning` or `paused` → `watching`, where a `planning` entry without a
  start date gets today's; progress rises to `episodes_total` for a `FINISHED` show →
  `completed` with `finished_on = today` (only if `library.auto_complete` is on, and only
  by a whole-numbered episode that was not marked before: playing an old one again does
  not finish a show today). A `rewatching` show becomes `completed` the same way with one more
  rewatch, and keeps its dates. `dropped` is never changed automatically. A finished show that
  the user put back to `watching` stays there, because its progress no longer rises.
  "Today" is the user's local date. The mark and the entry are written in one transaction.
- **An edit by the user** creates an entry only when it names a status. A score is at most
  100 and a day must be in the calendar. Blank notes are stored as none.
  A `progress` that is set marks the episodes up to it and takes the marks after it. A show put on
  `rewatching` from another list begins at 0 and loses its marks and positions; the history stays.
- **Collections** hold only shows that are on a list: a show that leaves the lists leaves them too,
  and deleting a collection leaves its shows on theirs. One that is a custom list on the connected
  AniList account goes with it, on either side ([08](08-metadata-and-trackers.md#custom-lists)).
- **`library_entries.updated_at`** moves with every real change, by a second at least, so that a
  change in the second of a sync is one the tracker does not know. It moves only then,
  since it is what sync compares.
- **Continue watching** (Home) is derived, not stored. A show is a candidate when a
  `watch_progress` row of it changed in the last `library.continue_days` days. Left out
  are shows with status `completed` or `dropped`, flagged shows, shows with nothing watched
  and nothing started, a `FINISHED` show whose last episode was watched, and a show in
  `continue_hidden` until it has progress newer than `hidden_at`. The target is the
  episode in progress if there is one. "Last watched" goes by time. An episode is in
  progress when it has a position, no watched mark, and either comes after the last watched
  episode or was played since: one that was left for a later one is not. Without an episode
  in progress, the target is the next whole number after the last watched episode, if the
  stored airing data (or a `FINISHED` show's episode count) shows that it is out; it is
  marked as not listed, and its card opens the show page instead of playing. Otherwise the
  show waits: it is listed after the others, and names a coming airing only when it is that
  very episode. The target is **new** when it aired after the last watched episode was
  finished: its air time is worked out from `next_airing_at` and `next_airing_episode`, one
  episode a week, for whole numbers only. The list does not read `local_files`. A database
  of version 0.1 may hold lists in `source_episodes`; where one has an unwatched entry
  after the last watched episode, that entry is the target and counts as listed.
- **The watchlist's next episode** is the Continue watching target, without its age limit
  and its hiding. A show of which nothing is watched or started starts after
  `library_entries.progress`. It is offered only when the target is listed, which today
  means an episode that was started. "Last watched" is the newest `updated_at` of a
  `watch_progress` row that is watched or has a position.
- **The history is read in pages** of at most 200 by `(started_at, id)`, newest first: a
  row that arrives or goes while the list is open neither skips another nor repeats one.
  Removing a sitting leaves marks and positions.
- **Recent searches** are stored only while `search.remember` is on, and only the newest
  20 are kept. Switching the setting off deletes nothing.
- **Changing a show's ID** ("Wrong show?",
  [08](08-metadata-and-trackers.md#wrong-show)) moves its rows in one transaction
  ([G56](17-decisions.md)), but only if they came with the guess
  ([G57](17-decisions.md)). A row came with it when it is not older than
  `source_refs.updated_at`; a sitting counts from its end. The new ID keeps that time only
  if it had nothing of its own, and has the time of the move otherwise: its rows then count
  as older, and stay with it when the user changes the match again. Nothing moves from an
  ID under which an import has brought rows: the file names that show by its ID, so dates
  cannot tell what came with the guess. When both IDs have a row:

  | Table | What stays |
  |---|---|
  | `watch_progress` | Per episode, the position with the newest `updated_at`. Watched under either ID is watched, since the earlier time |
  | `history_events` | Every row |
  | `source_refs` | Per provider, the address with `manual = 1`, else the newest |
  | `source_episodes` | The lists of the address that stays |
  | `library_entries` | The status of the newest `updated_at`, but `completed` or `dropped` under the new ID survives a `watching` from the old one; the higher progress and rewatch count; the earlier start date; both notes; the tags and collections of both; private where either is; the higher priority; anything else from the newest that has it. Counts as a local change |
  | `collection_entries` | The rows go with those of `library_entries` |
  | `continue_hidden` | The later time |
  | `show_playback_prefs` | The row with the newest `updated_at` |
  | `local_groups`, `local_files` | The rows take the new ID, also when nothing else moves, and the groups become `manual` |
  | `tracker_links`, `sync_conflicts`, `sync_outbox`, `notifications` | The rows take the new ID |

  Whether the show is completed is judged again by the new ID's episodes, also when only the
  old ID had an entry. One that was completed when it reached the old show's last episode goes
  back to `watching` if the new show has more or is not over. One whose progress is all of the
  new show becomes `completed`, on the day the last mark was set, if `library.auto_complete` is
  on. A status the user chose stays: `completed` before the last episode, or `watching` after
  it. While AniList has not described the new show, nothing is judged, so its row in `shows` is
  stored first where possible.

  `shows`, `images`, `episode_metadata`, `skip_times` and `notified_episodes` do not move:
  they describe an AniList ID, not what the user did. A table added later with an
  `anilist_id` needs its own row here. A match set by hand in the local library
  (`local_group_match`) is not this: it changes the group and its files and moves nothing
  else.
- **Removing a show from the watchlist** deletes its `library_entries` row. With "forget
  progress" its `watch_progress` and `continue_hidden` rows go too; the history stays in
  both cases. For each tracker account the show's `tracker_links` row gets
  `local_removed = 1`, and a show without a link gets a marker link, so that the next sync
  does not bring the show back ([08](08-metadata-and-trackers.md#removing-a-show)).
- **Shows without an AniList ID** are local groups and files with `anilist_id` NULL.
  Nothing else is recorded for them until they are matched
  ([04](04-local-library.md#4-match)).
- **Clearing history** (`history_clear`) has four scopes, each one transaction:

  | Scope | Empties |
  |---|---|
  | `events` | `history_events` |
  | `progress` | `history_events`, `watch_progress`, `continue_hidden` |
  | `searches` | `recent_searches` |
  | `all` | All four |

  None of them touches `library_entries`, and its count is not worked out again. The user
  is warned that trackers keep their own record. An episode that plays meanwhile and counts
  as watched is marked again at its next save, also after "forget progress" on its show.
  That mark keeps a watchlist entry in step and never creates one, so a show that was
  removed stays removed; an episode watched later adds it as usual ([05](05-player.md)).

## Settings storage

The registry in `crates/storage` holds the type, default and limits of every key. Settings
are rows in `settings`, keyed by the dotted names in [09-settings.md](09-settings.md),
values as JSON. A missing row means the default. So does a row whose key is unknown, whose
text is no JSON or whose value is not allowed: the row stays and a warning is logged.

- The host keeps a typed in-memory copy and emits nothing on change; the frontend
  refetches through the query cache after `settings_set`.
- A write is checked first, then stored, then put into the copy. A value that is refused
  changes nothing and gives `app.setting_invalid` with the parameter `key`; the reason in
  `detail` never repeats the value.
- Three classes say who may write a key: the page; a dialog the host opens (the three
  player paths, which the page may only clear); the host alone
  (`playback.embedded_disabled_reason`, `updates.skipped_version`). The internal keys of
  [09](09-settings.md#internal-keys) are in a list of their own that is never sent to the
  page, and the page cannot set them.
- A reset deletes the rows, so that the defaults hold again. It leaves the internal keys,
  the two keys of the host and the rows this version does not know.
- Setting `advanced.log_level` to `debug` also stores the time in `advanced.debug_since`.
  A check that runs once a minute sets the level back to `info` after 24 hours, and at once
  when the stamp is missing or the clock was set back by more than five minutes.

## Secrets

Tracker access and refresh tokens are stored through the `keyring` crate in the Secret
Service (GNOME Keyring, KWallet) ([G17](17-decisions.md)): service `moonreel`, account
`anilist` or `mal`, value a JSON object
`{access_token, refresh_token, expires_at, lasts_s}`.

When the keychain gives any error on a write (no Secret Service running, as can happen in
Steam Deck's Gaming Mode), the tokens go to `<data>/tracker-tokens.json` instead: a JSON
object from tracker name to the same value, written beside itself and renamed, with file
mode `0600`. The fallback is logged; the page shows no notice of it. A token found in the
file is newer than one in the keychain, and counts before it. It is moved into the keychain
the next time it is read while the keychain answers; its entry then leaves the file, and the
file stays. With a working keychain the file exists
too, holding `{}`.

Tokens never appear in the database, logs, events or diagnostics. A client ID may stand
in the database (`tracker_accounts.client_id`, and the settings for an own one), but not in
logs or diagnostics.

Signing out of a tracker deletes its tokens from both places. "Delete all data" removes
the file and does not ask the keychain, so its entries stay.

## Caches and their limits

A stored time that lies in the future counts as old: the clock was changed.

| Cache | Kept in | Lifetime | Limit and removal |
|---|---|---|---|
| Fields of the show page | `shows` | 6 h for a `RELEASING` show, 7 days otherwise | Renewed when the show page is opened after that |
| Shows nothing refers to | `shows` | 90 days since AniList last answered about the show, on the show page or in a list | At start, rows that the watchlist, positions, history, favourites and local files do not name are deleted, flagged rows among them. Stubs stay |
| Rows of Home that come from AniList | `catalog_answers`, `shows` | 1 h (trending, airing today), 6 h (the others). Out of date at once when the question is another one: a new season, a new day, other shows on the lists it is about | Like all of `catalog_answers`: at start, those fetched more than 90 days ago are deleted |
| Filtered lists, schedules | `catalog_answers`, `shows` | 1 h | |
| Genres and tags, studios, people, characters, a show's voices | `catalog_answers`, `shows` | 7 days | |
| The profile at AniList, what an account has to do with a show | `catalog_answers` | 1 h | Deleted with the account. While AniList cannot be asked, the old answer stands |
| The profile at MyAnimeList; its suggestions; its score, rank and popularity of a show | `catalog_answers` | 1 h; 6 h; 7 days | Deleted with the account. While MyAnimeList cannot be asked, the old answer stands |
| The activity, and whom the user follows | Nowhere | | The page has them until 5 min after their tab was left |
| The favourites | `favourites` | 1 h | Replaced together; deleted with the account |
| Episode titles, synopses, air dates | `episode_metadata` | 7 days, by the oldest row of the show | All rows of a show are replaced together |
| Skip times | `skip_times` | 30 days when segments were found, 1 day when none | |
| Pictures: covers, banners, portraits, frames of local videos, and the narrower ones made of them | `images` and `<cache>/images/` | No expiry; a cover or banner is used while its address is the show's current one, a frame while the file has its size and time of change | `storage.image_cache_mb` (in MiB, default 500): when a new picture goes over it, the least recently used go. No single picture over 8 MiB. At start, files that no row names are deleted |

- A narrower picture goes with the one it was made of when that one is replaced, and on its
  own when it was not used for the longest time.
- Version 0.1 kept portraits in `images/assets/` and frames in `images/ep-thumbs/`, without
  rows. The sweep at start removes them.
- A stale answer stays in use while the service cannot be reached: the show page, the rows
  of Home, the answers kept beside them and the episode titles show what is stored, however
  old. Skip times are the
  exception: a stored answer past its lifetime is not used.
- There is no cache of a title search: it always asks AniList.
- A lifetime of 24 h for the list fields of a show is used in two places only: "Wrong
  show?" asks AniList for a title again when the row is older, and an ID that AniList did
  not return is not asked for again that long (kept in memory).

These lifetimes are also how Moonreel honours AniList's "no mass collection" rule: it
stores only what the user has looked at or keeps on a list.

## Import and export

### Moonreel's own export

`library_export` writes one JSON file, to a temporary file first, so that a failed export
never replaces a good one. The dialog proposes `moonreel-library-<date>.json`.

```json
{
  "format": "moonreel-library",
  "version": 2,
  "exported_at": "2026-12-25T18:00:00Z",
  "entries":  [ { "anilist_id": 154587, "mal_id": 52991, "title": "Sousou no Frieren",
                  "status": "watching", "progress": 12, "score": 85,
                  "started_on": "2026-10-03", "finished_on": null, "rewatches": 0,
                  "notes": null, "private": false,
                  "hidden_from_status_lists": false, "priority": 0, "tags": [],
                  "collections": ["Rainy days"], "added_at": 1759500000, "updated_at": 1766600000 } ],
  "shows":    [ { "anilist_id": 21, "mal_id": 21, "title": "One Piece" } ],
  "progress": [ { "anilist_id": 154587, "episode": "13", "position_s": 734.2,
                  "duration_s": 1420.0, "watched": false, "watched_at": null, "mode": "sub",
                  "updated_at": 1766685600 } ],
  "history":  [ { "anilist_id": 154587, "episode": "12", "started_at": 1766600000,
                  "ended_at": 1766601400, "seconds_watched": 1390, "backend": "mpv",
                  "was_local": false, "mode": "sub" } ],
  "hidden":   [ { "anilist_id": 21, "hidden_at": 1766690000 } ],
  "collections": [ "Rainy days" ]
}
```

Version 2 came with rewatching, the private flag, the hidden flag, the priority, tags and
collections; a file of version 1 is still read. `collections` names all of them, also the empty
ones. `shows` names the shows that have rows but are on no list, and `hidden` lists the shows
removed from Continue watching. Not part of the export: settings, tokens, tracker
accounts with their links and conflicts, the library folders and their files, recent
searches and every cache. A list that is left out is empty, and so is a field that may be
null; a sitting from before the version was kept has `"mode": null`.

`library_import` checks the whole file before it writes anything, and writes in one
transaction. It refuses a file from a newer `version` (`library.import_newer`), one that
cannot be read (`library.import_unreadable`), and as `library.import_invalid` one that is
not this format, is over 64 MiB, or holds a value that is not possible:

| Value | Limit |
|---|---|
| Show ID, MyAnimeList ID | Not 0 |
| Progress count | 100 000 |
| Score | 100 |
| Rewatches | 1 000 000 |
| Notes | 1 MiB |
| Priority | 2 |
| Name of a tag or a collection | 1 KiB |
| Title | 4 KiB |
| Episode number | Not empty, 64 bytes, no control character |
| Seconds | 0 to 10 000 000 |
| A time | 0 to the year 2100 |
| A day | In the calendar |

The import only adds. Importing the same file twice changes nothing the second time, and
`updated_at` moves only for a real change.

| What | Both sides have it |
|---|---|
| Status | The file's, if its count is higher, but `completed` or `dropped` here is not undone by `watching` there. At an equal count, `completed` or `dropped` in the file only over an entry that is still as the history import of version 0.1 made it: `watching`, not changed since it was added, and with no score, days, notes or rewatches. Otherwise the one here |
| Count, rewatches | The higher |
| Score, finishing day | The one here; the file's where there is none |
| Starting day, day added | The earlier. An older day added alone does not move `updated_at` |
| Notes | Both, as separate paragraphs, unless one already holds the other |
| Tags, collections | Those of both |
| Private, priority | Set where either has it; the higher |
| Hidden from the status lists | The one here |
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

The answer counts what changed: shows added to a list, entries that got more, episodes,
sittings and removals from Continue watching.

After an import, what AniList knows of the new shows is fetched in pages of 50 IDs, at
background priority. A failure, being offline included, does not fail the import. One task
does this fetching, for every show the watchlist, a position or the history names that
AniList has not described: at the start (once the notice of the first run is accepted),
after an import, and at the first answer AniList gives after a request that failed. It
keeps to what [08](08-metadata-and-trackers.md#what-is-fetched) says of flagged and
unknown IDs.

## Reset and uninstall

Settings → Advanced offers four actions, each behind a confirmation that names what goes.
The uninstallers remove the program only; the data folder's location is documented in the
README.

| Action | Removes | Stays |
|---|---|---|
| Clear image cache (`app_reset`, `image_cache`) | Every `images` row and its file | |
| Clear metadata cache (`app_reset`, `metadata_cache`) | `shows` rows that the watchlist, positions, history, favourites and local files do not name, whatever their age; `catalog_answers`; `skip_times` | Stubs, `episode_metadata`, pictures, recent searches, the local library, the tracker tables, the leftover tables of version 0.1 |
| Reset all settings (`settings_reset`) | Every key the page may set, those without a control among them | Internal keys, so the setup does not come back; the two keys only the host sets |
| Delete all Moonreel data (`app_reset`, `everything`) | The data, cache and log folders, the window-state file and the configuration folder once empty, the players' sockets and their folder once empty | The user's media folders, files the user saved through a dialog, keychain entries, folders of another identifier, the program |

**Delete all** needs a database that could be opened; one of a newer version counts. It
first makes sure that the data folder is one it may empty and can write into, then writes
`delete-all.pending` into the data folder and ends the app. After the event loop has
ended, and with it the windows, the files go and the marker last. A marker that is found
at a start means the deletion was cut off or a file would not go: it is finished before
any folder is made or anything opened, and the marker goes whether or not every file did,
so that a later start cannot delete what has been made since. A marker that cannot be read
deletes nothing. The marker is locked while the files go, so that a start in the meantime
waits and does not run beside it. A second request while one is under way is refused.
Since the database goes, the next start runs the first-run setup again.

The guard (`moonreel_storage::DeleteAll`):

1. Targets come from `AppPaths` alone. A setting, a row, the marker or the page can only
   protect a folder.
2. A folder is emptied only if it is absolute, is neither the whole disk nor the home folder
   or above it, and is named as the system names Moonreel's (the bundle identifier, and
   `moonreel` for the sockets). A run for testing has its own one folder instead, and
   touches neither the configuration nor the socket folder of the system.
3. The marker can name folders to protect: an entry that is or holds one is left. The list
   is always empty today, because Moonreel keeps no file of the user's in its own folders.
4. Links are never followed.
5. A folder that may hold what is not Moonreel's loses only what has the shape of what
   Moonreel writes there, and a folder inside it only once it is empty. That is so for one
   that is itself a link (the link stays), and always for the folder of the sockets:

   | Folder | What goes |
   |---|---|
   | Data | The files whose name starts with `moonreel.db`; what version 0.1 left in `engine/` and `tools/`, known by its records; in `logs`, the log files, whose names start with `moonreel.log.` |
   | Cache | In `images`, the files named by a hash, what is left of one being written, and what version 0.1 left in `assets/` and `ep-thumbs/`; the sockets; `moonreel-scratch` |
   | Logs, where the system has a place of its own for them | The log files |
   | Sockets | The sockets that have the name of a player's, and then the folder if empty |

   `tracker-tokens.json` has no shape in this list, so it stays in a data folder that is a
   link.

The start and "Clear image cache" delete pictures by the same shape, in every folder: a
picture goes only if it is named as Moonreel names one (`moonreel_common::picture`).

A file saved through a dialog must not lie in a folder that Moonreel uses for its own
files, the data, cache, log and configuration folders, also everywhere below what such a
link leads to, where "Delete all" would leave most files: the library export and the
diagnostics bundle are refused there (`app.export_in_own_folder`).
