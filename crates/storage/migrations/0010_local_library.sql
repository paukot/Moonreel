-- SPDX-License-Identifier: GPL-3.0-or-later
-- Local-first anime library tables (docs/04-local-library.md, docs/07-data-and-storage.md).

CREATE TABLE library_roots (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  path            TEXT    NOT NULL UNIQUE,
  label           TEXT    NOT NULL,
  enabled         INTEGER NOT NULL DEFAULT 1,
  last_scanned_at INTEGER
);

CREATE TABLE local_groups (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  root_id         INTEGER NOT NULL REFERENCES library_roots(id) ON DELETE CASCADE,
  rel_path        TEXT    NOT NULL,
  parsed_title    TEXT    NOT NULL,
  parsed_season   INTEGER,
  parsed_part     INTEGER,
  parsed_year     INTEGER,
  inferred_kind   TEXT    NOT NULL,                  -- 'series' | 'movie' | 'ova' | 'special'
  anilist_id      INTEGER,
  match_status    TEXT    NOT NULL DEFAULT 'unmatched', -- 'matched' | 'needs_review' | 'unmatched'
  confidence      REAL,
  manual          INTEGER NOT NULL DEFAULT 0,
  updated_at      INTEGER NOT NULL,
  UNIQUE (root_id, rel_path)
);
CREATE INDEX local_groups_anilist ON local_groups(anilist_id);
CREATE INDEX local_groups_status ON local_groups(match_status);

CREATE TABLE local_files (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  group_id        INTEGER NOT NULL REFERENCES local_groups(id) ON DELETE CASCADE,
  anilist_id      INTEGER,
  path            TEXT    NOT NULL UNIQUE,
  size_bytes      INTEGER NOT NULL,
  mtime_unix      INTEGER NOT NULL,
  episode         TEXT,                              -- '1', '13.5'; NULL for standalone movies/extras
  episode_sort    REAL    NOT NULL DEFAULT 0,
  kind            TEXT    NOT NULL DEFAULT 'episode', -- 'episode' | 'movie' | 'ova' | 'special' | 'extra'
  variant         TEXT,                              -- e.g. 'color', 'v2' (G72: multiple files per episode allowed)
  sidecar_path    TEXT,
  resolution      TEXT,                              -- '1080p', '2160p', '720p'
  audio_tags      TEXT,                              -- e.g. 'Dual Audio'
  video_codec     TEXT,                              -- e.g. 'x265', 'AV1', 'H.264'
  release_group   TEXT,                              -- e.g. 'EMBER', 'Judas', 'DB'
  missing         INTEGER NOT NULL DEFAULT 0,
  added_at        INTEGER NOT NULL
);
CREATE INDEX local_files_group ON local_files(group_id);
CREATE INDEX local_files_anilist ON local_files(anilist_id);
