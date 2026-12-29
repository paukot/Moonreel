-- SPDX-License-Identifier: GPL-3.0-or-later
-- What the engine and the download queue kept (G73). No version reads it any more. The files
-- that were downloaded stay where they are: only the rows that named them go.

DROP TABLE download_files;
DROP TABLE downloads;
DROP TABLE engine_manifest;
DROP TABLE engine_health;
DROP TABLE engine_packs;
