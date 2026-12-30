-- SPDX-License-Identifier: GPL-3.0-or-later
-- What else an entry can say on AniList or MyAnimeList. `status` may also be `rewatching` now.
ALTER TABLE library_entries ADD COLUMN private INTEGER NOT NULL DEFAULT 0;                    -- 0 or 1
ALTER TABLE library_entries ADD COLUMN hidden_from_status_lists INTEGER NOT NULL DEFAULT 0;   -- 0 or 1
ALTER TABLE library_entries ADD COLUMN priority INTEGER NOT NULL DEFAULT 0;                   -- 0 to 2
ALTER TABLE library_entries ADD COLUMN tags TEXT NOT NULL DEFAULT '[]';                       -- JSON: names, sorted

-- JSON: what else the tracker held when the two sides last agreed. NULL: not known, as for a
-- link made before.
ALTER TABLE tracker_links ADD COLUMN remote_details TEXT;

-- How scores are written there. NULL: not asked yet.
ALTER TABLE tracker_accounts ADD COLUMN score_format TEXT;

-- The user's own lists. AniList calls them custom lists.
CREATE TABLE collections (
  id           INTEGER PRIMARY KEY,
  name         TEXT    NOT NULL UNIQUE,
  on_anilist   INTEGER NOT NULL DEFAULT 0,         -- 1: the connected account has a list of this name
  created_at   INTEGER NOT NULL
);

-- Only shows that are on a list. Without a foreign key to `library_entries`, whose rows are
-- replaced when they change.
CREATE TABLE collection_entries (
  collection_id INTEGER NOT NULL REFERENCES collections (id) ON DELETE CASCADE,
  anilist_id    INTEGER NOT NULL,
  PRIMARY KEY (collection_id, anilist_id)
) WITHOUT ROWID;
CREATE INDEX collection_entries_show ON collection_entries (anilist_id);
