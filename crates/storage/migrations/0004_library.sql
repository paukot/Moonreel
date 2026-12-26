-- SPDX-License-Identifier: GPL-3.0-or-later
-- The library, and what is kept beside it (docs/07-data-and-storage.md).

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

CREATE TABLE skip_times (
  mal_id       INTEGER NOT NULL,
  episode      TEXT    NOT NULL,
  segments     TEXT    NOT NULL,                   -- JSON: [{kind, start, end, episode_length}]
  fetched_at   INTEGER NOT NULL,
  PRIMARY KEY (mal_id, episode)
);

CREATE TABLE recent_searches (
  query        TEXT PRIMARY KEY,
  used_at      INTEGER NOT NULL
);                                                 -- newest 20 kept

-- 1: a tentative match. A near tie can score high, so `confidence` alone does not say it.
ALTER TABLE source_refs ADD COLUMN needs_check INTEGER NOT NULL DEFAULT 0;
