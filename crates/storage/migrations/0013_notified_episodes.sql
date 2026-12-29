-- SPDX-License-Identifier: GPL-3.0-or-later
-- Deduplicates desktop notifications for newly aired or newly detected local episodes.

CREATE TABLE notified_episodes (
  anilist_id   INTEGER NOT NULL,
  episode      TEXT    NOT NULL,
  notified_at  INTEGER NOT NULL,
  PRIMARY KEY (anilist_id, episode)
);
