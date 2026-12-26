-- SPDX-License-Identifier: GPL-3.0-or-later
-- Whether an import has brought rows under the ID of an address, which names its show by
-- that ID (docs/07-data-and-storage.md, Rules the schema cannot express).
ALTER TABLE source_refs ADD COLUMN imported INTEGER NOT NULL DEFAULT 0;
