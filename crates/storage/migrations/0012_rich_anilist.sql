-- SPDX-License-Identifier: GPL-3.0-or-later
-- Rich AniList detail payload (recommendations, studios, characters, staff, tags, trailer,
-- episode titles) plus cached per-episode synopses from Kitsu.

ALTER TABLE shows ADD COLUMN detail_extra_json TEXT;

CREATE TABLE episode_metadata (
    anilist_id INTEGER NOT NULL,
    episode_number TEXT NOT NULL,
    title TEXT,
    synopsis TEXT,
    airdate TEXT,
    fetched_at INTEGER NOT NULL,
    PRIMARY KEY (anilist_id, episode_number)
);
