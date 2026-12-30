-- SPDX-License-Identifier: GPL-3.0-or-later
-- What AniList answered to a question that is not about one show: a row of Home, a filtered
-- list, a week of airings, a studio. The shows themselves are in `shows`.
CREATE TABLE catalog_answers (
  key          TEXT PRIMARY KEY,
  value        TEXT    NOT NULL,                   -- JSON
  fetched_at   INTEGER NOT NULL
);

-- The two lists of Home were kept as a setting. They are asked for again.
DELETE FROM settings WHERE key = 'catalog.home_cache';
