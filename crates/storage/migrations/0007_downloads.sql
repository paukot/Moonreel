-- SPDX-License-Identifier: GPL-3.0-or-later
-- The download jobs. A row is written by the queue alone (docs/06-downloads.md).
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
  target_path  TEXT    NOT NULL DEFAULT '',        -- '' until it is chosen
  order_index  INTEGER NOT NULL,
  created_at   INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
CREATE INDEX downloads_state ON downloads(state, order_index);
