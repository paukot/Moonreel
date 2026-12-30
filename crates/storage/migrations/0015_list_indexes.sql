-- SPDX-License-Identifier: GPL-3.0-or-later
-- Every list leaves out the shows AniList flags. There are few of them, and without an index of
-- their own each list reads the whole show cache to find them.
CREATE INDEX shows_flagged ON shows(anilist_id) WHERE is_adult;
-- When each show was watched last, answered from the index alone.
CREATE INDEX watch_progress_show ON watch_progress(anilist_id, updated_at);
CREATE INDEX library_entries_status ON library_entries(status);

-- A show has one cover, the largest AniList gives, and the smaller widths are made from it. The
-- file of the other one is removed as one that no row names.
DELETE FROM images WHERE key LIKE 'cover:%:large';
UPDATE images SET key = substr(key, 1, length(key) - length(':extra_large'))
  WHERE key LIKE 'cover:%:extra_large';
