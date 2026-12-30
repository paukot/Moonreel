-- SPDX-License-Identifier: GPL-3.0-or-later
-- The episode number in the name of a file. `episode` is the one within the show the file is
-- linked to: a number that runs on over the seasons is another one there.
ALTER TABLE local_files ADD COLUMN file_episode TEXT;
UPDATE local_files SET file_episode = episode;
