-- SPDX-License-Identifier: GPL-3.0-or-later
-- What happened while the user was elsewhere, for the list behind the bell. `subject` names what
-- it is about, so that the same thing is told once.
CREATE TABLE notifications (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  kind         TEXT    NOT NULL,                     -- aired | new_files | sync_conflict | sign_in_ended | app_update
  subject      TEXT    NOT NULL,
  anilist_id   INTEGER,                              -- the show it opens
  notice       TEXT    NOT NULL,                     -- JSON: the kind and the parameters of its text
  created_at   INTEGER NOT NULL,
  read_at      INTEGER,
  UNIQUE (kind, subject)
);
