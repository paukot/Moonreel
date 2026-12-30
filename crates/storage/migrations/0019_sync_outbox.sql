-- SPDX-License-Identifier: GPL-3.0-or-later
-- What was changed here and has not reached a tracker yet. One row for each show and tracker:
-- several quick changes are one request.
CREATE TABLE sync_outbox (
  tracker         TEXT    NOT NULL,
  anilist_id      INTEGER NOT NULL,
  action          TEXT    NOT NULL,                  -- push | delete
  version         INTEGER NOT NULL DEFAULT 1,        -- counts the changes, so that one made during a request is not lost
  due_at          INTEGER,                           -- NULL: given up, until the user asks again
  attempts        INTEGER NOT NULL DEFAULT 0,        -- that failed since the last change
  error           TEXT,                              -- the code of the last failure
  PRIMARY KEY (tracker, anilist_id)
) WITHOUT ROWID;

-- The newest change on the tracker that a sync has read, in the tracker's own time, and when the
-- whole list was read last. NULL: never.
ALTER TABLE tracker_accounts ADD COLUMN pulled_through INTEGER;
ALTER TABLE tracker_accounts ADD COLUMN full_pull_at INTEGER;
