-- SPDX-License-Identifier: GPL-3.0-or-later
-- When AniList last answered what a folder is, as its name is read now. NULL: not yet.
ALTER TABLE local_groups ADD COLUMN asked_at INTEGER;
