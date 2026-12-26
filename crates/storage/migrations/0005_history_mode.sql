-- SPDX-License-Identifier: GPL-3.0-or-later
-- The version a sitting was in (docs/07-data-and-storage.md).

-- NULL for a sitting stored before this.
ALTER TABLE history_events ADD COLUMN mode TEXT;   -- sub | dub
