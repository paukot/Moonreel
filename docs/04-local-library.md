# 4. Local library (`crates/library`)

Moonreel plays files that are already on the disk. The user names one or more folders
(for example `/home/<user>/Anime`), and Moonreel reads them to find video files, to tell
episodes from movies and extras, and to match each folder to an AniList entry.

This document describes what the code does today. What it does not do yet is listed at
the [end](#not-built).

## Core invariants

1. **Strictly read-only.** Scanning, parsing, matching and watching never rename, move,
   create, change or delete anything inside a library folder
   ([G70](17-decisions.md)). The scanner reads directory entries and file metadata
   (size, modification time) and nothing else. Thumbnails are written to Moonreel's own
   image cache, never beside the video.
2. **No `tauri` dependency.** `crates/library` depends on `common` and `storage` only
   ([G51](17-decisions.md)). It asks AniList nothing itself: the host hands it a
   `MetadataLookup`, a small trait that the host implements over `crates/catalog`.
3. **Works without a connection.** A scan without a lookup still finds and groups every
   file. My Library, a cached show page and playback need no network once the files are
   indexed.

## When a scan runs

| Trigger | With AniList matching | Rule |
|---|---|---|
| Start of the app | Yes, once the first-run notice is accepted | Only if `library.auto_scan_on_startup` is on (default). On a first run the folders are walked at once without matching, and matched after the notice is accepted |
| A change inside a watched folder | Yes, once the notice is accepted | Only if `library.watch_folders` is on (default). See [The watcher](#the-watcher) |
| "Scan" in My Library or in the settings (`local_scan`) | Yes | Also asks for the groups that AniList answered within the last day |

Only one scan runs at a time. A scan that is asked for while another runs returns at
once with no summary, and the page says nothing of it; it is not queued.

A scan goes through every enabled folder in turn. A folder that is not there (a drive
that is not mounted) is skipped with a line in the log, and its files keep their rows.
When AniList cannot be asked, the matching ends and the scan does not: the files of every
folder are found first, and `library.match_failed` is told at the end.

While it runs, the host sends `moonreel://library/scan-progress` with the folder, the
phase (`walking`, `matching`, `done`) and the counts. When a scan added, changed or lost a file, or matched a group, the
host sends `moonreel://library/changed` and the page reads its lists again.

When a scan that started by itself found new files and
`notifications.new_episodes` is on, the desktop shows one notification with their number.

## Pipeline

```
Library folders (table library_roots)
   │
   ▼  1. Walk (scanner.rs, on a blocking thread)
Video files and the subtitle files beside them
   │
   ▼  2. Group (scanner.rs)
One group for each folder that holds videos; one for each video directly in the root
   │
   ▼  3. Parse and store (parser/, storage)
Group: title, season, part, year, kind.  File: episode, kind, variant, tags
Folders that are read as before and files whose path, size, time, subtitle file, episode and kind are unchanged are skipped
Files that are gone are marked missing
   │
   ▼  4. Match (matcher.rs, only with a lookup)
Ten titles to AniList at a time → score → follow sequels → matched / needs_review / unmatched
   │
   ▼  5. Place (placement.rs, only with a lookup)
A file whose number is above the count of its show → the sequel that has it
```

### 1. Walk

- **Videos:** `.mkv`, `.mp4`, `.webm`, `.avi`, `.m4v`, `.mov`, `.ts`.
  **Subtitles:** `.ass`, `.ssa`, `.srt`, `.vtt`, `.sub`. Case does not matter.
- Entries whose name begins with a dot are skipped, files and folders alike.
- Links are followed. A folder that was visited already, by its real path, is not entered
  again, so a link that points back up does not loop.
- A folder that cannot be read is skipped with a warning in the log.

### 2. Group

- A video that lies **directly in the library folder** is a group of its own, named after
  the file.
- Every other **folder that holds videos** is one group, named after the folder. A folder
  that only holds other folders is no group, so `Show/Season 1` and `Show/Season 2` are two
  groups and `Show` is none.
- A folder whose name says only a season, a part or a kind (`Season 2`, `OVA`, `Specials`,
  `Series`, `02. Movies`) has the title of the nearest folder above that names a show, and
  its season and year where it has none of its own (films take no season). The library folder itself is not asked.
- A folder with one of these names gives its videos to the group of the folder above it,
  and each of them has the kind `extra`: `Extras`, `Extra`, `Bonus`, `NCOP`, `NCED`, `OP`,
  `ED`, `PV`, `CM`, `Menus`, `Menu`, `Trailers`, `Promos`, `Credits`, `Creditless`,
  `Scans`, `OST`. Directly below the library folder there is no folder above, and it is
  an ordinary group.

A group is identified by its folder and its path below it, so a rescan updates the same
row and keeps its match. When the name is read otherwise than before (another title,
season, part or kind, after an update of Moonreel), a match that was not made by hand
becomes `needs_review`, and the matcher tries again.

### 3. Parse and store

The parser is a pure function over a name, with no file access. Dots and underscores
count as spaces. It reads:

| From | It takes |
|---|---|
| A folder name | Title, season (`S02`, `Season 2`, `2nd Season`), part (`Part 2`, `Cour 2`), year, release group, and a kind: `movie` (the words "movie" or "film"), `ova` ("OVA", "OAD"), `special` (the word, or season 0), else `series`. What follows a `+` is there besides the show and names no kind: `Show S01+OVA` is a series |
| A file name | The same, and the episode number (also `13.5`), a variant (`- color`), resolution, video codec, audio tags, and a kind (below) |

The title ends at the first of these, and at "+ OVA", "+ Movies" or "+ Specials". It ends at
"Complete" or "Batch" too, but only where nothing of a title follows: `The Complete Show`
is one.

The kind of a file, by the first rule that fits:

1. `extra`: it is in an extras folder, or its name has `NCOP`, `NCED`, `Creditless`, `PV`,
   `Trailer` or `Menu` as a word, or ends in `- OP` or `- ED`.
2. `ova`: the name has "OVA" or "OAD", with or without a number (`OAD1`).
3. `movie`: no episode number, and the name has "movie", "film" or a year.
4. `special`: an episode number with a decimal point, episode 0, or season 0 (`S00E15`).
5. `episode`: any other episode number.
6. `movie`: no episode number at all.

An episode number has a mark: `S01E03`, `- 03`, `EP 3`, `E03`. A file with two episodes
(`S01E01-E02`) counts as the first. Without a mark, the first or last number of the name
counts (`01.mkv`, `Show 01.mkv`), but only where the folder has several videos and the
name does not say "movie" or "film": alone, `Mob Psycho 100` is a title. In the same way
a single digit after `E` (`E1`) counts behind a dash or beside other videos only.

Names the parser is tested against (`crates/library/tests/parser_test.rs`):

| Pattern | Example |
|---|---|
| Season folder with a release-group file inside | `Secrets of the Silent Witch S01 1080p Dual Audio WEBRip DD+ x265-EMBER/[EMBER] Silent Witch - … - 03 V2.mkv` |
| Underscores, and a second part | `[DB]86_-_01_(Dual Audio_10bit_BD1080p_x265).mkv`, `86 Part 2` |
| Decimal episodes and another cut of one episode | `… - S01E13.5.mkv`; `… - S01E10.mkv` beside `… - S01E10 - color.mkv` |
| Dots as separators | `Chainsmoker.Cat.S01.1080p.NF.WEB-DL…` |
| A movie directly in the library folder, with a year or other scripts in its name | `Colorful.Stage.The.Movie.A.Miku.Who.Cant.Sing.2025.1080p….mkv` |
| A season in words, and an episode number that runs on over the seasons | `[Erai-raws] Kusuriya no Hitorigoto 3rd Season - 03 […].mkv`; `[SubsPlease] Kusuriya no Hitorigoto - 60 (1080p) […].mkv` |
| What a release adds to the title | `[Reaktor] Serial Experiments Lain - Complete […]`; `[Reaktor] Fullmetal Alchemist Brotherhood + OVA Complete v2 […]/… - E01 v2 […].mkv` |
| Specials as season 0, and an ending beside the episodes | `[Trix] Shingeki no Kyojin S00E07 (OAD1) (…).mkv`; `[DB]Nichijou_-_ED_(…).mkv` |
| An extras folder | `Extras/…` gives `extra`, whatever the file is called |

**Subtitle files.** A subtitle file in the same folder belongs to a video when its name
without the ending equals the video's, or begins with it and a dot (`foo.en.ass` for
`foo.mkv`). The first one found is stored in `local_files.sidecar_path` and given to the
player ([05](05-player.md#what-the-player-is-given)).

**What is skipped and what goes missing.** A file whose path, size, modification time
and subtitle file are as stored is not parsed or written again. A stored file that the
walk did not find is marked `missing`; it is not deleted, and it loses the mark when it
is back. "Clean up N missing" in My Library (`local_purge_missing`) deletes the rows of
missing files, never a file.

### 4. Match

Only groups that are neither matched nor set by hand are matched. Once AniList has answered
for one, `local_groups.asked_at` keeps the time, and the scans that start by themselves ask
for it again only after a day: a download changes the folder every few seconds, and AniList
allows few requests. It is asked for at the next scan when its folder is read as another
title, season, part, year or kind, when AniList did not answer, and when the scan was
started by hand.

1. **Ask.** The titles go to AniList ten at a time. A group with a season or a part above
   1 asks for `<title> Season <n> Part <n>`, an OVA group for `<title> OVA`.
   When no answer to that scores 0.65, the plain title is asked for as well: AniList may
   call the same part "2nd Season" or "Cour 2", and step 3 gets there from the first one.
2. **Score** every candidate from 0 to 1. The title score is the best over the English,
   romaji and native titles and the synonyms: 55 % Damerau-Levenshtein similarity and 45 %
   shared words. Titles are compared without case, accents and signs: an apostrophe leaves
   nothing behind (`JoJo's` is `JoJos`), any other sign parts two words.

   The season and part are read off the end of each title first (`Season 3`, `3rd Season`,
   `Part 2`, `Cour 2`, `III`, `2`), so the names are compared alone, and then the numbers:

   | The candidate's title says | The title score is |
   |---|---|
   | The season and part of the folder, however it writes them | As it is |
   | "Part 2" for season 2, or the other way round | At most 0.92 |
   | No number, where the folder has one: the way goes on in step 3 | At most 0.90 |
   | Another season or part | At most 0.60 |
   | The folder's name before a colon (`86: Eighty Six` for `86`), for a series | At least 0.68, so that it is to check |

   Then:

   | Rule | Change |
   |---|---|
   | The folder's year equals the candidate's | +0.08 |
   | The years differ by two or more | −0.08 |
   | Movie group, candidate is a movie | +0.08 |
   | Series group, candidate is TV or ONA | +0.04 |
   | Series group, candidate is a movie | −0.08 |
   | OVA group, candidate is an OVA | +0.08 |
   | Special group, candidate is a special | +0.06 |
   | Movie, OVA or special group, candidate is a TV series: the files would count as its episodes | −0.40 |
   | The candidate has not aired yet | −0.20 |

3. **Follow sequels.** For a group with season *n* or part *n* above 1, where the best
   candidate's titles do not name that number, the matcher follows the `SEQUEL` relation
   *n* − 1 times, through TV, short TV and ONA entries only. On the way to a season, an
   entry that AniList calls a second part ("Season 3 Part 2") does not count. When there is no
   such entry, or AniList does not answer, the group gets at most `needs_review`.
4. **Tier**, by the score of the best candidate:

   | Score | Status | Result |
   |---|---|---|
   | 0.85 and above | `matched` | The group has the AniList ID |
   | 0.65 to 0.85 | `needs_review` | The group has the ID, and is also listed under "Unmatched" in My Library, so that it can be checked |
   | Below 0.65, or no candidate | `unmatched` | The group has no ID. It can be played from My Library and matched by hand |

**The ID belongs to the group.** `local_groups.anilist_id` is the match, and every file
of the group carries a copy of it, except one that step 5 placed. One folder is one show; a
file cannot be matched alone. Several groups may share one ID (a season spread over two folders), and then the
show has the files of all of them.

**A match by hand** (`local_group_match`) sets the ID with confidence 1 and marks the
group `manual`. No scan changes a manual match, also not one that was made while it ran. Clearing it leaves the group unmatched
and manual, so it is not matched again by itself. "Wrong show?" on a show's page does the same
for every group that has its ID ([08](08-metadata-and-trackers.md#wrong-show)). When the ID of a
`needs_review` group is confirmed, its files stay where step 5 placed them; any other match by
hand gives all of them to the show, under the numbers in their names.

### 5. Place

Some releases count on over the seasons (`Kusuriya no Hitorigoto - 60`), and AniList splits
some seasons in parts (the 22 episodes of `Shingeki no Kyojin/Season 3` are two entries).
So a whole number above the episode count of the show moves on along `SEQUEL`, less that
count each time, until it fits: episode 60 is episode 12 of the third season.

- The number in the name stays in `local_files.file_episode`; `episode` is the one within
  the show, and with `anilist_id` it is what the rest of the app reads.
- TV, short TV and ONA entries come first, and a special only where there is no other sequel.
  The way ends at an entry that has not aired, or has ended without a known count. A file
  that finds no place stays with the show of its folder, under its own number.
- A folder of a later season is placed only when one of its files is within the count.
  Without one, `Show 2nd Season - 30` may count from either season.
- Nothing is placed in a group that was matched by hand. In an OVA or special group a number
  that is too high makes the match `needs_review` instead.
- When a group is linked to another show, its files have the numbers of their names again.

## The watcher

`crates/library/src/watcher.rs` watches every enabled library folder, with its
subfolders, through the `notify` crate. It writes nothing.

- It reacts to a created, changed, renamed or removed video or subtitle file, and to any
  change of a folder. Reads are ignored, and so are names that begin with a dot (a
  download in progress under a hidden name, a sync tool's folder).
- Events are gathered. When files came, went or got another name, a scan starts 3 s after the
  last event, so a folder that is being copied is scanned once, and at most 30 s after the
  first where it is never quiet.
- A file that is only written to, as a download is all the time, has a new size and nothing
  else. A scan follows 5 minutes after the first of those events, so downloads that run for
  hours cost one scan in 5 minutes.
- Adding, removing, enabling or disabling a folder changes what is watched at once.
- With `library.watch_folders` off nothing is watched.
- A folder that cannot be watched (the system's limit of watches is reached, the folder
  is not there) is left out with a warning in the log. Its changes are found by the next
  scan.

## What the rest of the app reads

| Command | Gives |
|---|---|
| `local_roots_list`, `local_root_add`, `local_root_remove`, `local_root_set_enabled` | The library folders, each with how many files it has and their size. A folder is picked in a dialog the host opens ([G41](17-decisions.md)); one that is listed already is refused with `library.root_duplicate`, and one inside another, or around it, with `library.root_nested`: a file belongs to one folder |
| `local_scan` | Starts a scan and returns its summary |
| `local_availability` | For every matched show: counts of episodes, movies and extras, their size, the number of missing files and when the last file was added, with the cached AniList data |
| `local_shows` | The same shows for My Library: each as a card, what its files take in each folder, their resolutions, whether one has several languages of sound, and how many episodes were watched |
| `local_show_files` | The files of one AniList ID |
| `local_unmatched_list`, `local_group_files` | The groups that are unmatched or need review, each with what is stored of the show it is taken for, and the files of one group |
| `local_group_match` | Sets or clears a match by hand |
| `local_reveal_file` | Shows a file in the file manager |
| `local_purge_missing` | Removes the rows of missing files |

Frame thumbnails of episodes are made on demand by the image protocol
([03](03-architecture.md#images)), not by the scanner.

## Not built

- **No match for a single file.** A folder that mixes two shows becomes one group with
  one ID.
- **No counting back.** A single file with a season and a number above its count (`Show 2nd
  Season - 30`) keeps both.
- **Sequels only.** A folder named `Movie 2` or `OVA` is matched by its title alone. The
  matcher follows no `SIDE_STORY`, `PARENT` or `PREQUEL` relation.
- **No use of the episode count** or of the file names in the score: only the folder's
  title, year and kind count. A folder whose title gives no candidate is not tried again
  with the title of its files.
- **An extras folder inside a season folder only.** `OVA`, `OVAs` and `Specials` folders
  are ordinary groups.
- **No second subtitle file is stored.** Only the first one beside a video is; the
  player looks for the others when the file is played.
- **No scan is queued.** A change that arrives while a scan runs is found by the next one.
