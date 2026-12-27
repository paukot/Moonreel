-- SPDX-License-Identifier: GPL-3.0-or-later
-- The downloaded files, and what a job has to remember while its file is put in place
-- (docs/06-downloads.md, Finish).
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

ALTER TABLE downloads ADD COLUMN placing TEXT;          -- JSON; set once the target folder may be touched
ALTER TABLE downloads ADD COLUMN subtitle_warning TEXT; -- 'fetch_failed' | 'kept_beside'
ALTER TABLE downloads ADD COLUMN was_invalid INTEGER NOT NULL DEFAULT 0;  -- failed the check once
ALTER TABLE downloads ADD COLUMN keeps_anyway INTEGER NOT NULL DEFAULT 0; -- the user keeps a short file
ALTER TABLE downloads ADD COLUMN conflict TEXT;         -- 'adopt' | 'replace': the user's word on a taken name
