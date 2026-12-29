# 1. Product scope

## What Moonreel is

Moonreel is a free, local-first desktop anime library and player for Linux and the Steam
Deck. Users bring their own anime files (seasons, multi-cour splits, multi-season packs,
standalone movies, OVAs and extras), and Moonreel turns those folders into a poster-forward
library with AniList's metadata. It plays them in its own window, or in `mpv`, VLC, Syncplay
or a custom command.

It has no streaming scrapers, no built-in downloader, no account system of its own, no
telemetry and no monetisation.

## Goals

1. **Effortless local recognition.** Point Moonreel at an existing downloads or anime
   folder, no matter how messy the release-group names, nested multi-season packs or loose
   movie files are. It recognizes them without ever renaming or moving a single file.
2. **Rich discovery with what is on disk in view.** Browse AniList's catalogue, with a badge
   on everything that is already on disk and ready to play.
3. **First-class playback.** A player in the window, and external `mpv` under full control:
   exact resume, watch progress, AniSkip for intros and outros, the next episode after a
   countdown, ranges of episodes and the media keys of the desktop. VLC, Syncplay and custom
   commands can be started too.
4. **A cinema layout in Moonlit clothing.** A billboard, rows of cards, a preview, and a
   title page with tabs, in Moonreel's own palette, type and tokens
   ([D13](17-decisions.md)).
5. **Accounts that are worth connecting.** AniList and MyAnimeList are integrated as far as
   their APIs allow, and nothing depends on having one ([D7](17-decisions.md)).
6. **Usable with a keyboard and a controller, at every window size.** Every screen works
   with mouse, keyboard and gamepad, from a half screen to a large one, and on a Steam Deck
   (1280×800).
7. **Translatable.** No user-visible string is hard-coded.

## Non-goals

| Non-goal | Reason |
| --- | --- |
| Streaming scrapers or video downloading | Users bring their own files ([D8](17-decisions.md), [D10](17-decisions.md)). |
| Renaming, moving or reorganizing user video files | Media folders are strictly read-only so torrent seeding and personal layouts stay untouched ([G70](17-decisions.md)). |
| Android, iOS, Ubuntu Touch, Windows, macOS | Linux x86-64 and Steam Deck only ([D4](17-decisions.md)). |
| A watch-together protocol of its own | Syncplay is launched instead ([G5](17-decisions.md)). |
| Local-network media server (DLNA / Jellyfin / Plex server) | Desktop client for local/mounted storage, not a server. |
| Multiple profiles, parental controls | One profile per install ([G20](17-decisions.md)). |
| Accounts, cloud sync of Moonreel's own data | Local SQLite and JSON export/import. A tracker mirrors the list and holds nothing else of Moonreel's. |
| Posting on AniList: activity texts, replies, messages, reviews, forum entries | Moonreel is a library. What is social is read, and written only by single taps ([G82](17-decisions.md)). |
| Kitsu as a tracker | It is the source of episode titles and synopses only ([D7](17-decisions.md)). |
| Manga, light novels, music | Anime only. |
| Store listings, code signing, sponsorship | [D3](17-decisions.md). |

## Anti-goals

- **Modifying user media folders.** Moonreel never writes sidecar files, `.nfo` files or
  renamed copies into library roots, and never deletes anything there
  ([G70](17-decisions.md)).
- **Looking like another service.** The layout works the way people know it. Colours,
  letterforms, sounds, artwork and names are Moonreel's own ([D13](17-decisions.md)).
- **Moving by itself.** No video, trailer or carousel starts without being asked
  ([G69](17-decisions.md)).
- **Silent network behaviour.** Every contacted host is listed in
  [13-legal-and-distribution.md](13-legal-and-distribution.md#network-endpoints) and in
  Settings → Privacy.
- **Breaking offline.** Once scanned, the entire local library, cached artwork, watch
  progress, history and playback work with zero internet connection.

## Feature list

`built` is in the app today. `planned` is decided and not built, and
[16-roadmap.md](16-roadmap.md) says at which stage it comes. An ID is never given to another
feature. A planned feature that takes the place of a built one names it: once it is there,
the older row goes and its number stays unused.

### Home and discovery

| ID | State | Feature |
| --- | --- | --- |
| F-HOME-1 | built | One featured show at the top of Home, with its artwork, its story and one button: the show to go on with, else up to six of this season that are switched by hand |
| F-HOME-2 | built | Continue watching: a row of shows with their progress, resumed with one click |
| F-HOME-3 | built | My Library: a row of what is on disk |
| F-HOME-4 | built | Rows for this season by weekday, trending, popular, upcoming and the watchlist, each with badges for what is on disk |
| F-HOME-5 | planned | A billboard of up to six shows, the first being the one that is being watched if it is on disk, with Play or Resume, More info and the list button. Takes the place of F-HOME-1 |
| F-HOME-6 | planned | Rows from the user's own library: up next on disk, new on disk, ready to start, airing today from the list, finish the franchise, watch again |
| F-HOME-7 | planned | Rows for finding something: top 10 of the week, "Because you watched", the genres watched most |
| F-HOME-8 | planned | Rows can be shown, hidden and put in order in the settings |
| F-DISC-1 | built | Discover: AniList search with genre, format and sort, and badges for what is on disk |
| F-DISC-2 | built | Schedule: the shows of this season by weekday, or only those on disk |
| F-DISC-3 | planned | Browse: one catalogue in place of Browse, Search and Discover (F-DISC-1), with filters for genres, tags, year, season, format, status, score, episodes, duration, source, country, what is on disk and what is on the list. Back finds the same results at the same place |
| F-DISC-4 | planned | Search from anywhere, with results while typing: on disk, on the list, on AniList, studios and people, pages of the app |
| F-DISC-5 | planned | A calendar of the week with times, countdowns and marks for what is on the list and on disk. Takes the place of F-DISC-2 |
| F-DISC-6 | planned | Pages for studios, staff and characters, with their works and what of them is on disk |

### Cards

| ID | State | Feature |
| --- | --- | --- |
| F-CARD-1 | built | Poster cards with a badge for what is on disk and a menu |
| F-CARD-2 | planned | 16:9 cards with a real frame for episodes on disk, and cards with a large rank for the top 10 |
| F-CARD-3 | planned | A preview of a card, by pointer or key: facts, two lines of the story, Play or Resume, list status, More info |
| F-CARD-4 | planned | A quick view: the show in a dialog, with its first episodes on disk and a link to its page |
| F-CARD-5 | planned | Rows that are one stop for the Tab key, page by page for the pointer, and remember their card |

### Local library

| ID | State | Feature |
| --- | --- | --- |
| F-LOC-1 | built | Several read-only library folders, picked in a dialog of the system |
| F-LOC-2 | built | Recursive scan in the background, at start, on request and when a folder changes, with live progress. Files that did not change are not read again |
| F-LOC-3 | built | Parser for the names of files and folders: release groups, `S01E01`, `13.5`, `Part 2`, multi-season packs, standalone movies, alternate cuts, `Extras/`, sidecar subtitles |
| F-LOC-4 | built | Automatic AniList matching that follows relations, with tiers of confidence |
| F-LOC-5 | built | My Library: all, TV, movies, OVA and specials, or unmatched; sorted by recently added, title, score, year or episodes; with a filter by name |
| F-LOC-6 | built | Review of what was not matched: match it to AniList, or play it directly |
| F-LOC-7 | planned | Filters for watch state, folder, resolution, dual audio and incomplete seasons, and a table beside the grid |
| F-LOC-8 | planned | Disk use by show and by folder |

### Show page

| ID | State | Feature |
| --- | --- | --- |
| F-SHOW-1 | built | Banner, poster, titles (English, Romaji, native), synopsis, format, year, status, genres, tags, score, studios, episode count, next airing time |
| F-SHOW-2 | built | Related seasons, parts, movies and OVAs from AniList as cards, showing which are on disk |
| F-SHOW-3 | built | Episodes with the tags of their files (resolution, dual audio, codec, release group), a choice between alternate cuts, progress, Play and "Play with…", unwatched only, marking several at once, and reveal in folder |
| F-SHOW-4 | built | Extras and bonus files that were found on disk |
| F-SHOW-5 | built | "Wrong show?": another match for a folder that is linked |
| F-SHOW-6 | built | Characters with their voice actors, staff, and "More like this" |
| F-SHOW-7 | planned | A title page with tabs: episodes, more like this, details, cast and staff, related, reviews, extras. The open tab is kept when the page is left |
| F-SHOW-8 | planned | A switcher between the seasons of a franchise, above the episodes and beside the player |
| F-SHOW-9 | planned | Rankings, how scores and statuses are spread, external links, and the summaries of five reviews that open on AniList |
| F-SHOW-10 | planned | The trailer, opened in the browser |

### Playback

| ID | State | Feature |
| --- | --- | --- |
| F-PLAY-1 | built | Play in external `mpv` with full JSON IPC control |
| F-PLAY-2 | built | Play in VLC, Syncplay or a custom command (launch-only) |
| F-PLAY-3 | built | Resume at the exact second, with a question first if wanted |
| F-PLAY-4 | built | Next, previous, replay, pick an episode, and the next one by itself after a countdown |
| F-PLAY-5 | built | Skip intro, outro and recap (AniSkip via `mal_id`), by hand or automatically |
| F-PLAY-6 | built | Subtitles on and off, sidecar subtitles, subtitle size and delay, audio delay, speed, volume |
| F-PLAY-7 | built | Now-playing bar with remote controls, for the players outside the window |
| F-PLAY-8 | built | Media keys and now-playing data of the desktop (MPRIS) |
| F-PLAY-9 | built | Play a range of local episodes back to back |
| F-PLAY-10 | built | `libmpv` player in the window, with a theatre page and a mini player |
| F-PLAY-11 | built | In the window only: audio and subtitle tracks, chapters, frame steps, loops, aspect, zoom and rotation, screenshots, media data |
| F-PLAY-12 | planned | "Up next" with a frame of the next episode, and at the end of a show the next season or something like it |
| F-PLAY-13 | planned | A queue for the session, and shuffle for a show |
| F-PLAY-14 | planned | A sleep timer: after this episode, or after some minutes |
| F-PLAY-15 | planned | Audio track, subtitle track, subtitle delay and speed remembered for each show |

### List, history and statistics

| ID | State | Feature |
| --- | --- | --- |
| F-LIB-1 | built | Local watchlist with statuses: Watching, Planning, Completed, Paused, Dropped |
| F-LIB-2 | built | Score (0–10 in half steps), start and finish dates, rewatches, private notes |
| F-LIB-3 | built | History: what was watched on each day, clearable |
| F-LIB-4 | built | Export and import of Moonreel's library and progress as JSON |
| F-LIB-5 | built | A desktop notification when an episode airs or new files appear, off by default |
| F-LIB-6 | planned | Rewatching as a sixth status, begun with "Watch again?" and counted at the end |
| F-LIB-7 | planned | One list editor for everything an entry holds, opened from cards, the show page and the list |
| F-LIB-8 | planned | Collections of the user's own, as tabs of the list and as rows on Home |
| F-LIB-9 | planned | The list as a compact table with a +1 button, and changes to several shows at once |
| F-LIB-10 | planned | History with a frame for each episode, and resume or replay from there |
| F-LIB-11 | planned | Statistics from the local history: time, episodes, days, genres, formats, studios, years and scores |
| F-LIB-12 | planned | A notification centre in the app: airings, new files, sync conflicts, sign-ins that run out, updates |

### Accounts: AniList and MyAnimeList

All of it is optional. Without an account none of these controls is shown outside the
settings.

| ID | State | Feature |
| --- | --- | --- |
| F-TRK-1 | built | Sync of status, progress and score, with conflicts shown side by side. Sign-in needs a client ID of one's own. The sync still has faults that can change a list on the tracker; F-TRK-2 is what ends them |
| F-TRK-2 | planned | A sync that loses nothing on either side: no rewatch count, score or progress is overwritten, MyAnimeList's list is read before it is written, and a show that was removed stays removed |
| F-TRK-3 | planned | Sync that is prompt and seen: a change goes out within seconds, waits while offline, keeps to the limits of the service, and says what waits or failed |
| F-TRK-4 | planned | Sign-in with one click and the browser, an own client ID still possible, and a summary before the first sync |
| F-TRK-5 | planned | The full entry on both sides: dates, rewatches, private flag, priority, tags and custom lists, and notes if turned on |
| F-TRK-6 | planned | Scores in the format of the account: 100 points, 10 with a decimal, 10, stars or faces |
| F-TRK-7 | planned | A profile page with the avatar, and AniList's statistics beside the local ones |
| F-TRK-8 | planned | Favourites: shows, characters, staff and studios |
| F-TRK-9 | planned | "Recommended for you", and a vote on recommendations |
| F-TRK-10 | planned | What the people the user follows made of a show, and AniList's notifications |
| F-TRK-11 | planned | An activity feed with likes, read when it is opened and never polled |
| F-TRK-12 | planned | MyAnimeList's statistics, suggestions, score, rank and popularity |

### Everywhere

| ID | State | Feature |
| --- | --- | --- |
| F-UI-1 | built | Dark Moonlit theme (default) and light theme |
| F-UI-2 | built | Full keyboard operation |
| F-UI-3 | built | Controller mode: spatial navigation, larger targets, on-screen hints |
| F-UI-4 | built | All strings translatable; language switch without restart |
| F-UI-5 | built | Diagnostics export and log viewer |
| F-UI-6 | planned | A layout for every window from 640×480 up |
| F-UI-7 | planned | Arrow keys move between cards and rows as a gamepad does, and each row remembers its place |
