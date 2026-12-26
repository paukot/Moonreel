-- SPDX-License-Identifier: GPL-3.0-or-later
-- The image cache, and the larger of AniList's two covers beside the one of a card.
ALTER TABLE shows ADD COLUMN cover_url_extra_large TEXT;

CREATE TABLE images (
  key          TEXT PRIMARY KEY,                   -- 'cover:<id>:large', 'cover:<id>:extra_large', 'banner:<id>'
  url          TEXT NOT NULL,
  file         TEXT NOT NULL,                      -- relative path in the image cache, with '/'
  bytes        INTEGER NOT NULL,
  fetched_at   INTEGER NOT NULL, last_used_at INTEGER NOT NULL
);
