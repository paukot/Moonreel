-- SPDX-License-Identifier: GPL-3.0-or-later
-- Optional tracker OAuth accounts, per-show sync links, and conflict queue
-- (docs/08-metadata-and-trackers.md). Tokens are never stored in SQLite.

CREATE TABLE tracker_accounts (
    tracker         TEXT PRIMARY KEY,
    username        TEXT NOT NULL,
    user_id         TEXT NOT NULL,
    client_id       TEXT,
    status          TEXT NOT NULL DEFAULT 'connected',
    last_synced_at  INTEGER,
    created_at      INTEGER NOT NULL
);

CREATE TABLE tracker_links (
    tracker                  TEXT NOT NULL,
    anilist_id               INTEGER NOT NULL,
    remote_media_id          TEXT NOT NULL,
    remote_entry_id          TEXT,
    remote_status            TEXT NOT NULL,
    remote_progress          INTEGER NOT NULL DEFAULT 0,
    remote_score             INTEGER,
    synced_local_updated_at  INTEGER NOT NULL,
    local_removed            INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (tracker, anilist_id)
);

CREATE TABLE sync_conflicts (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    tracker     TEXT NOT NULL,
    anilist_id  INTEGER NOT NULL,
    kind        TEXT NOT NULL,
    local_json  TEXT NOT NULL,
    remote_json TEXT,
    created_at  INTEGER NOT NULL,
    UNIQUE (tracker, anilist_id)
);

CREATE INDEX idx_sync_conflicts_tracker ON sync_conflicts (tracker);
