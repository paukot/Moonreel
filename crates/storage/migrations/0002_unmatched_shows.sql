-- SPDX-License-Identifier: GPL-3.0-or-later
-- Search results that have no AniList match yet (fallback mode) get a local id.
CREATE TABLE unmatched_shows (
  local_id     INTEGER PRIMARY KEY AUTOINCREMENT,
  provider     TEXT NOT NULL, query TEXT NOT NULL, result_index INTEGER NOT NULL,
  source_title TEXT NOT NULL,                      -- '' while the title is not known
  created_at   INTEGER NOT NULL                    -- when a search last gave it
);
