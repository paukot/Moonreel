-- SPDX-License-Identifier: GPL-3.0-or-later
-- How the user plays a show: the tracks they chose, and the speed and subtitle delay they set.
-- A column is null while nothing was chosen, and then the settings decide.
CREATE TABLE show_playback_prefs (
  anilist_id     INTEGER PRIMARY KEY,
  audio          TEXT,                               -- JSON: "off", or the track's language and title
  subtitles      TEXT,                               -- the same
  subtitle_delay REAL,                               -- seconds
  speed          REAL,
  updated_at     INTEGER NOT NULL
);
