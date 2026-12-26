-- SPDX-License-Identifier: GPL-3.0-or-later
-- The image cache, the larger of AniList's two covers beside the one of a card, and when
-- AniList last answered about a show at all, which fetched_at does not say for a full row.
ALTER TABLE shows ADD COLUMN cover_url_extra_large TEXT;
ALTER TABLE shows ADD COLUMN seen_at INTEGER NOT NULL DEFAULT 0;

CREATE TABLE images (
  key          TEXT PRIMARY KEY,                   -- 'cover:<id>:large', 'cover:<id>:extra_large', 'banner:<id>'
  url          TEXT NOT NULL,
  file         TEXT NOT NULL,                      -- relative path in the image cache, with '/'
  bytes        INTEGER NOT NULL,
  fetched_at   INTEGER NOT NULL, last_used_at INTEGER NOT NULL
);
