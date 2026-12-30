-- SPDX-License-Identifier: GPL-3.0-or-later
-- What the tracker says of the account itself, as the last sync saw it.
ALTER TABLE tracker_accounts ADD COLUMN avatar_url TEXT;
ALTER TABLE tracker_accounts ADD COLUMN title_language TEXT;                -- english, romaji, native
ALTER TABLE tracker_accounts ADD COLUMN unread INTEGER NOT NULL DEFAULT 0;  -- notifications there

-- A copy of the favourites of the AniList account.
CREATE TABLE favourites (
  kind       TEXT    NOT NULL,         -- show, character, staff, studio
  id         INTEGER NOT NULL,         -- AniList's
  name       TEXT    NOT NULL,
  image_url  TEXT,
  place      INTEGER NOT NULL,         -- in the order the user gave them there
  PRIMARY KEY (kind, id)
) WITHOUT ROWID;
