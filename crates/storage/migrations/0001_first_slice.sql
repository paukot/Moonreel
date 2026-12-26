-- SPDX-License-Identifier: GPL-3.0-or-later
-- The tables of the first slice, with the full columns of
-- docs/07-data-and-storage.md.

CREATE TABLE settings (
  key          TEXT PRIMARY KEY,
  value        TEXT NOT NULL                       -- JSON
);

-- Catalog cache: one row per AniList entry Moonreel has seen.
CREATE TABLE shows (
  anilist_id      INTEGER PRIMARY KEY,
  mal_id          INTEGER,
  kitsu_id        INTEGER,
  title_romaji    TEXT,                            -- a stub keeps the source's title here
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
  cover_url       TEXT, cover_color TEXT, banner_url TEXT,
  next_airing_episode INTEGER, next_airing_at INTEGER,
  relations       TEXT NOT NULL DEFAULT '[]',      -- JSON: [{anilist_id, relation, title, format}]
  is_adult        INTEGER NOT NULL DEFAULT 0,
  fetched_at      INTEGER NOT NULL DEFAULT 0,      -- for cache TTL; 0 = never fetched (a stub)
  detail_level    INTEGER NOT NULL DEFAULT 0       -- 0 = list fields only, 1 = full
);
CREATE INDEX shows_mal ON shows(mal_id);

-- How the engine addresses a show, per provider.
CREATE TABLE source_refs (
  anilist_id   INTEGER NOT NULL,
  provider     TEXT    NOT NULL,
  kind         TEXT    NOT NULL,                   -- 'bridge' | 'fallback'
  token        TEXT,                               -- bridge
  query        TEXT, result_index INTEGER, source_title TEXT,   -- fallback
  verified     INTEGER NOT NULL DEFAULT 0,         -- 1 once a resolve confirmed the AniList id
  confidence   REAL,                               -- title-match score when not verified
  manual       INTEGER NOT NULL DEFAULT 0,         -- set by "Wrong show?"
  updated_at   INTEGER NOT NULL,
  PRIMARY KEY (anilist_id, provider)
);

-- Episode lists from the engine (cache with a timestamp).
CREATE TABLE source_episodes (
  anilist_id   INTEGER NOT NULL,
  provider     TEXT    NOT NULL,
  mode         TEXT    NOT NULL,                   -- 'any' when the pack's mode_scope is 'links' (ani-cli 5.2.4); else 'sub' | 'dub'
  episodes     TEXT    NOT NULL,                   -- JSON array of episode-number strings, in order
  fetched_at   INTEGER NOT NULL,
  PRIMARY KEY (anilist_id, provider, mode)
);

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
  backend      TEXT    NOT NULL,
  was_local    INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX history_events_time ON history_events(started_at DESC);

CREATE TABLE engine_packs (
  id           TEXT PRIMARY KEY,
  ani_cli_version TEXT NOT NULL, ani_cli_sha256 TEXT NOT NULL,
  provider     TEXT NOT NULL,
  bridge_protocol INTEGER, bridge_sha256 TEXT,
  origin       TEXT NOT NULL,                      -- 'bundled' | 'signed' | 'untested'
  state        TEXT NOT NULL,                      -- 'installed' | 'active' | 'revoked'
  fallback_only INTEGER NOT NULL DEFAULT 0,        -- 1: no bridge, or its self-test reported a mismatch
  mode_scope   TEXT,                               -- 'links' | 'all'; NULL without a bridge
  installed_at INTEGER NOT NULL
);

CREATE TABLE engine_health (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  at           INTEGER NOT NULL,
  op           TEXT NOT NULL, pack_id TEXT NOT NULL, mode TEXT NOT NULL,
  outcome      TEXT NOT NULL,                      -- 'ok' or an error code
  show_key     TEXT,                               -- hashed show identity, for the "different shows" rule
  duration_ms  INTEGER NOT NULL
);                                                 -- trimmed to the newest 500 rows
