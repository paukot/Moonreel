-- SPDX-License-Identifier: GPL-3.0-or-later
-- What choosing between packs needs to know about each, and the signed list
-- (docs/12-updates.md, Engine packs).
ALTER TABLE engine_packs ADD COLUMN activated_at INTEGER;   -- NULL: never active. Rises with each change of the active pack
ALTER TABLE engine_packs ADD COLUMN test_result TEXT;       -- 'passed' | 'failed' | 'unclear'; NULL: never tested
ALTER TABLE engine_packs ADD COLUMN tested_at INTEGER;
ALTER TABLE engine_packs ADD COLUMN accepted_after INTEGER; -- untested packs: release time of the newest listed pack when the user accepted it
UPDATE engine_packs SET activated_at = installed_at WHERE state = 'active';

-- The list that was accepted last, as it was signed. One row, so that the list and its
-- number cannot disagree.
CREATE TABLE engine_manifest (
  only_row     INTEGER PRIMARY KEY CHECK (only_row = 1),
  signed       BLOB    NOT NULL,                   -- the signature, an empty line and the JSON
  sequence     INTEGER NOT NULL,
  signed_by    TEXT    NOT NULL,                   -- 'current' | 'spare'
  accepted_at  INTEGER NOT NULL
);
