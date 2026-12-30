# 2. Screens and flows

What each screen shows and does, as it is built. The look is
[`DESIGN.md`](../DESIGN.md); input and shortcuts are
[14](14-i18n-and-accessibility.md); the player behind the watch screen is
[05](05-player.md). Labels in quotation marks are the English texts of `src/locales/en/`.

## Conventions

- A screen works with a pointer, a keyboard and a controller
  ([14](14-i18n-and-accessibility.md#input-modes)).
- **Loading** is a skeleton in the shape of the content, never a full-screen spinner.
  Nothing is drawn for the first 400 ms. After 8 s a line says what is waited for:
  "Asking AniList…" or "Loading…" (`src/components/Waiting.tsx`).
- **A failed read** is a box with the error's title and body, "Retry" where a retry can
  help, and "Export diagnostics" for `app.internal` (`src/components/LoadError.tsx`).
  Where cached data is on screen, the failure is one line above it instead.
- **A failed action** is a toast in the danger colour, with the text of the error code
  ([10](10-errors-and-recovery.md)).
- **Empty** says what belongs there and offers one button.
- Every show title follows `ui.title_language`: English, then romaji, then native, then
  the title that was stored, then "Untitled show".
- A show that has files in the library carries a badge with a drive icon wherever it is
  a card: "Movie", "N eps" or "On disk".
- Grids and long lists are virtualised; rows scroll sideways and draw three cards beyond
  what is seen. A row is one stop for the Tab key: Left and Right move in it, Home and End go to
  its ends. The arrows at its sides move it by a page.
- **Preview.** On Home a card opens a preview when the pointer rests on it, or by the key `I`:
  "Play" or "Resume", the list, "More info", facts, genres, what is on disk and two lines of the
  synopsis. Not in controller mode and not at `xs`: there `I` opens the quick view.
- **Quick view.** "More info" opens the show in a dialog: facts, synopsis, "Resume episode N" or
  "Play episode N", the list button, the first three episodes on disk, and "Open page". Closing
  it goes back to the card.
- A context menu opens on a right click, a long press, the Menu key or `Shift+F10`.

## Routes

A hash router (`src/app/router.tsx`). Back follows the history.

| Path | Screen | In the top bar |
|---|---|---|
| `/` | Home | Home |
| `/library` | My Library | My Library |
| `/discover` | Discover | Discover |
| `/browse` | Browse: the season and trending lists as grids | Lights up Discover |
| `/search` | Search results | Lights up Discover |
| `/schedule` | Schedule | Schedule |
| `/show/:anilistId` | Show page | |
| `/show/local/:localId` | Show page of a group without an AniList ID | |
| `/watchlist` | Watchlist | Watchlist |
| `/history` | History | History |
| `/settings/:page?` | Settings | The menu at the end |
| `/watch` | The watch screen, outside the shell | |
| `/setup` | First-run setup, outside the shell | |
| `/dev/gallery` | Every component in its states; development builds only | |
| anything else | Goes to `/` | |

- While the setup is due, every path but `/setup` leads to it; afterwards `/setup` leads
  to `/`.
- At the first start of a run, `/` is replaced by the screen of `ui.start_screen`
  (`home`, `library`, `discover` or `watchlist`).
- A screen that throws is replaced, inside the shell, by the error's title and body with
  "Reload".
- If the database cannot be read (`storage.corrupt`, `storage.migration_failed`), one
  screen takes the place of the whole app: the error, "Restore backup" when a backup
  exists (`app_restore_backup`), "Start fresh" for a damaged database
  (`app_start_fresh`), "Export diagnostics" and "Quit".

## The shell

Every screen but `/watch` and `/setup` is drawn inside the shell.

```
   ◐   Home  My Library  Discover  Schedule  Watchlist  History          ⟳ Scanning…  [ Search anime… ]  (◯)
 [ banner, at most one ]
 ┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
 │  the screen: the only part that scrolls                                              ┌─────────┐ │
 │                                                                                      │  mini   │ │
 │                                                                                      │ player  │ │
 │                                                                                      └─────────┘ │
 └──────────────────────────────────────────────────────────────────────────────────────────────────┘
 [ now-playing bar, while an external player runs ]
```

**Top bar.** One bar over the screen, which scrolls under it: the mark and the six pages,
then a scan indicator, the search field and the menu "Accounts and settings". The menu leads
to Settings, and to its page for the accounts at AniList and MyAnimeList.

The bar is clear over the picture at the top of Home and of a show, and solid everywhere
else, and as soon as the page has scrolled. By the
[layout class](../DESIGN.md#layout-classes) it shows:

| Class | Pages | Scan indicator |
|---|---|---|
| `xs` | One menu, "Browse", with all six | Icon |
| `sm` | Icons, and the label of the current page | Icon |
| `md` and wider | Icons with labels | Icon and words |

What shows no words has them as a tooltip or as its name. The pages have one order
(`src/app/pages.ts`), and `Ctrl+1` … `Ctrl+6` and LB/RB go by it.

**Scan indicator.** Only while a scan runs: a link to My Library that reads "Scanning
<folder>…" or "Matching N…" (`moonreel://library/scan-progress`).

**Search field.** "Search anime…". Nothing is searched while typing: Enter goes to
`/search?q=<text>` and records the search (`history_record_search`). Focus opens the list
"Recent searches", newest first. `Ctrl+K`, `/` and controller Y focus the field; Escape
leaves it and keeps its text.

**Banner.** At most one, under the top bar, in this order:

1. Blocking, in the danger colour, not to be closed: the database has a fault that still
   lets the app run, or the first call to the host failed.
2. Update: "Moonreel <version> is available." with "What's new in <version>" and "Install
   and restart" or "Open download page"; then the download's progress, "Restart now", or
   the failure. Closing it puts it away for this run. Not shown on the Updates page.
3. Offline: "You are offline", "Retry" (`catalog_check_connection`, then every query on
   screen is read again), and a button to close it.

**Offline** means that requests to AniList really failed
(`moonreel://app/connection`), never a flag of the system. The banner is the only thing
that changes: screens go on showing what is cached.

**Toasts.** Bottom centre, above the now-playing bar, three at most. Five seconds; ten
with an action; an error stays until it is closed.

**Focus and scroll.** A new screen starts at its top with the focus on its heading. Back
and Forward bring back the scroll position a screen had, and a rail its sideways place.

## Home

`/`. The billboard, and under it rows of cards (`catalog_rows`, with `catalog_taste` for the
rows about what was watched).

**Billboard.** Up to six shows, one at a time: the first show of "Continue watching" whose
episode is on disk, then shows of this season that are not in "Continue watching". The title,
"N min left" or "New episode", the facts, "N episodes on disk", and the first sentences of the
synopsis. The gold button is "Resume episode N" or "Play episode N" ("Resume" and "Play" for a
film), and "Details" for a show with nothing to play, which leads to its page. Beside it "More
info" and the list button. "Previous show", "Next show" and one mark for each show turn it,
around both ends. It changes only when asked to, and Back finds the show that was left. Where
there is no wide picture, the poster stands beside the words.

**Rows**, in this order until the user changes it:

| Row | Cards | Its title leads to |
|---|---|---|
| "Continue watching" | Landscape: a frame of the episode, title, "Episode N", "Episode N, new" or "Episode N in 3 days", "N min left", progress. A press plays from the saved position, or opens the page of a show that waits | |
| "Up next on disk" | Posters with "Episode N" | |
| "New on disk" | Posters | `/library` |
| "Top 10 this week" | Posters with their place as a large numeral | `/browse?list=trending` |
| "Airing today from your list" | Posters with "Ep N in 2 hours" or "Ep N aired" | `/schedule` |
| "Because you watched <show>", up to two | Posters | |
| "Ready to start" | Posters: planned, and on disk | |
| "This season" | Posters with when the next episode airs | `/browse` |
| The three genres watched most, each by its name | Posters | `/discover?genre=…` |
| "Finish the franchise" | Posters: sequels of what was completed | |
| "Popular" | Posters | `/discover?sort=popularity` |
| "Coming next season" | Posters with when they start | |
| "Watch again" | Posters | |

- What each row holds is in [08](08-metadata-and-trackers.md#rows). A row is absent while it has
  nothing. Settings → General, "Home rows" hides rows and puts them in order (`home.rows`).
- **When it is asked for.** All of it when Home opens and nothing by scrolling
  ([G93](17-decisions.md)): first what the billboard and the first rows need, then the taste,
  then the other rows. AniList is asked again for rows that are out of date, and for those of
  the second group after everything else.
- **When it is drawn.** A row is drawn once it is less than the height of the window away. Until
  then skeletons hold its height, so that the page never moves.
- **A press** on any other card opens the page of its show. In controller mode and at `xs`, where
  cards have no preview, it opens the quick view.
- **A card's menu:** "Play episode N", "Open show", "More info", "Mark episode N as watched",
  "Remove from Continue watching" (`history_hide_continue`), and the five watchlist statuses.

States: skeletons in the shape of the billboard and the rows; one box with "Retry" when the
rows cannot be read; one line with "Retry" above AniList's rows when it cannot be asked, which
go on showing what is cached. While no folder is set and nothing is on this computer: "Add the
folder with your anime, and what is in it shows up here. Moonreel only reads it." with "Add
folder" and "Browse", below the billboard where there is one.

## My Library

`/library`. Works without a network once folders are scanned.

- **Header.** "Add folder" (`local_root_add`: the host opens the folder dialog, and a scan
  follows), and "Scan folders" (`local_scan`), which ends in the toast "Scanned N files
  across M folders (K matched)."
- **While a scan runs**, a line with a spinner: "Scanning folders for anime files…", then
  "Found N files across M folders — matching with AniList…".
- **Folders.** One chip for each folder with a button that removes it at once
  (`local_root_remove`: the folder leaves the library, the files stay). Beside them "N
  shows · M episodes · size", and "Clean up N missing" when files are gone from the disk
  (`local_purge_missing`).
- **Tabs.** "All", "TV", "Movies", "OVA & Specials", "Unmatched (N)".
- **Filter and sort.** "Filter your library…" over the three titles; "Sort by": "Recently
  added", "Title", "Score", "Year", "Episodes".
- **Grid.** Poster cards with format, year and episode count, and the drive badge. A
  click opens the show page.
- **Unmatched.** One row for each group that has no match or needs a look
  ([04](04-local-library.md#4-match)): the parsed title, "Needs review" or "Unmatched",
  the path. "Play directly" plays the group's first file; "Reveal in folder"
  (`local_reveal_file`); "Match on AniList" opens a search under the row
  (`catalog_search_metadata`), and "Select" settles it (`local_group_match`).

States: without folders "No media folders added yet. Point Moonreel at your anime folder
to index it read-only." with "Add folder"; a skeleton grid while loading; "No local anime
match your current filter." with "All". The reads and actions of this screen have no
error message yet.

## Discover

`/discover`. AniList's catalogue (`catalog_discover`).

- "Search AniList catalog…", applied 300 ms after typing stops.
- Selects: genre ("All genres" and sixteen genres), format ("All formats", "TV", "Movie",
  "OVA", "ONA", "Special"), sort ("Trending", "Most popular", "Highest rated", "Newest").
- A grid of poster cards; the drive badge is in the accent colour here and reads "On disk
  · N eps".
- Under the grid: "Previous", "Page N", "Next".

`?genre=` and `?sort=` (`trending`, `popularity`, `score`, `newest`) say what it begins with, for
the rows of Home that lead here. What is changed on the screen is not in the address, so it
begins again after leaving.
States: skeleton, error box with "Retry", "No anime found for these filters." with "Reset
filters".

## Browse

`/browse`. Where two of Home's headings lead: tabs "Airing this season" and "Trending now"
(`?list=trending`), and on the first the weekday tabs (`?day=0…6`). The lists
(`catalog_home`, cached, asked again when stale) are grids, with the note "These lists hold only the most popular shows. Use
the search for any other."

## Search

`/search`.

- Without `q`: the recent searches, each to be searched again or removed
  (`history_forget_search`), and "Clear all" (`history_clear('searches')`, after a
  question). With none: "Type a title in the search field to find a show."
- With `q`: "Results for “<query>”" (`catalog_search_metadata`), a grid of poster cards,
  and the checkbox "Exact match" (`?exact=`), which keeps the results whose title equals
  the query. Its starting value is the setting `search.exact`.

States: skeleton, "N results" for screen readers, error box with "Retry", "No results for
“<query>”." with "Check the spelling or try the Japanese title."

## Schedule

`/schedule`. The season list of Browse, filtered by the weekday of each show's next
episode: tabs "All" and Monday to Sunday, and a switch "In my library only". Poster
cards with "Ep N in 2 days". It is one day at a time, not a week's calendar.

## Show page

`/show/:anilistId`, and `/show/local/:localId` for a group without an AniList ID. A local
show that gets its ID while the page is open moves to the other address in place.

Data: `catalog_show` (cached, asked again when stale), and for shows with an ID
`local_show_files` and `catalog_episode_metadata`.

```
 ┌ banner, fading into the page ────────────────────────────────────────────────┐
 │ ┌────────┐  Title                                   [ On disk · 12 eps ]     │
 │ │ poster │  Native title                                                     │
 │ │        │  TV   2023   Finished   28 episodes   24 min   ★ 9.1              │
 │ └────────┘  Synopsis, three lines …                              Show more   │
 │ [ ▶ Continue Ep 5 |▾]  [ Watching ▾ ]  [ More ▾ ]                            │
 └──────────────────────────────────────────────────────────────────────────────┘
 ┌ sidebar ──────┐  Relations
 │ ★ 91%         │  Episodes                        Select   Unwatched only
 │ On disk       │   ▣  ✓  1   Title, one line of synopsis        1080p   ⋮
 │ Format, …     │   ▣     5   Title                12:04 of 23:40          ⋮
 │ Genres, Tags  │  Extras & Specials
 └───────────────┘  Characters · Staff · More like this
```

**Header.** Title with the drive badge; the native title; format, year, status, episode
count, length and score; "Episode N airs in 2 days" for a show on air; "Last updated …"
only when the cache is old and AniList could not be asked. "Check match" when the match
is in doubt, and "Match to AniList" on a local address: both open
["Wrong show?"](#wrong-show).

**Play button.**

| Label | Plays |
|---|---|
| "Continue Ep N" | The episode played last, if it was left part-way; else the first unwatched one after the furthest watched |
| "Play Ep N" | The first episode, when nothing is watched |
| "Watch again" | The first episode from the beginning, when all are watched |
| "Play", disabled | Nothing: no files |

Its arrow, "More ways to play": "Play from the beginning"; "Play a range…" (two fields,
from and to; only with a player that can be controlled, else a note says which player
can); and "Play with…", the players that are available, for this play only.

**Watchlist button.** "Add to watchlist", or the status. Its menu: "Watching",
"Planning", "Completed", "Paused", "Dropped" (`library_set_entry`), "Score and dates…"
and "Remove from watchlist".

- "Score and dates": a score in half points up to 10 or "No score", "Started",
  "Finished", "Times rewatched", "Notes" ("Kept only on this computer.").
- "Remove from watchlist?" has the checkbox "Also forget watched episodes and resume
  positions" (`library_remove`).

**"More".** "Open on AniList", "Refresh", "Wrong show?", "Copy title".

**Sidebar.** The score; an "On disk" card with the first file's resolution, codec, audio
and release group and "Reveal in folder"; the facts AniList has (format, dates, season,
studios, source, the three titles, genres); and tags, with spoilers behind "Show spoiler
tags (N)".

**Relations.** Every relation AniList names, as cards with the kind ("Prequel", "Sequel",
"Side story", …) and the drive badge.

**Episodes.** Only episodes that have a file are listed; "N available" says so when
AniList knows more.

- A row: a frame of the file, a tick when watched, the number, title and a line of
  synopsis, "12:04 of 23:40" and a progress bar when left part-way, and the file's facts
  ("2 cuts", "1080p", "Dual Audio").
- A click plays the episode. This is the play that may ask about
  [resuming](#resume-prompt).
- A row's menu: "Play", "Play from the beginning", the cuts when an episode has several
  files, "Mark as watched" or "Mark as unwatched", "Mark all up to here as watched"
  (`progress_set`), "Play with…", "Reveal in folder".
- "Select" turns the rows into checkboxes, with "Mark watched" and "Mark unwatched" for
  the chosen ones. "Unwatched only" hides the watched.
- Over 100 episodes: tabs "1–100", "101–200", … and a field "Jump to episode".
- When episodes before the furthest watched one are unmarked, a line offers: "Mark
  episodes 3–7 as watched too?"

In place of the list: skeleton rows; "Starts on <date>" for a show that has not begun;
"No local video files matched to this show yet." with "Manage folders".

**Extras & Specials.** The files of kind `extra`, each with "Play" and "Reveal in
folder".

**Characters, Staff, More like this.** Six, six and twelve cards, with "Show all (N)".

States: a header skeleton; an error box under the header (without "Retry" for a show
AniList does not have, and for a rate limit, which is tried again by itself); with a
cache, the page as cached.

### Wrong show?

A dialog, "Is this the right show?", that changes which AniList entry a show is.

- It says what the show is matched to now, or "No AniList entry yet".
- "Title on AniList" and "Search" (`catalog_search_metadata`); the results are a list to
  pick from, the current one marked "Current match".
- "Save" sends `catalog_rematch`. If the show has a list entry or watched episodes, a
  second step asks first: they move to the new entry with the match.
- Afterwards the page is that of the new show.

It also opens when a list or mark action is asked of a show without an AniList ID:
nothing is kept for a show that has no match.

## Player

The watch screen, `/watch`: the interface of the in-window player
([05](05-player.md#in-window-back-end-embedded)). It opens by itself when an in-window
session starts, and from the [mini player](#mini-player). It has no route state: all it
shows comes from the session's snapshot.

```
 ←  Show title
 ┌ video stage, 16:9 ─────────────────────────────────────────┐   Episodes  12   ⇅ ▦
 │                                            [ 1.25× ]       │   ▣ EP 1  Title
 │                                                            │   ▣ EP 2  Title  ✓
 │                                        [ Skip intro ]      │   …
 │  ━━━━━━━━●───────▒▒▒▒────────────────────────────────────  │
 │  ⏮ ⏸ ⏭  12:04 / 23:40  Chapter        🔊 ━━  ♪  CC  1×  ▢ ⛶ │   More like this
 └────────────────────────────────────────────────────────────┘   Related
 [ Auto Skip ] [ Auto Next ] [ Lights off ] [ Shortcuts ]     Prev  Next
 ┌ poster · Episode 5 · title · synopsis · [ Show page ] · 1080p · HEVC ┐
```

**Stage.** The video is drawn by the host under the page; the stage is the one part of
the page that is transparent ([05](05-player.md#the-video-surface)). One click toggles
pause, a double click fullscreen, a right click opens the menu. Over the stage: a short
note after a key ("Muted", "1.25×"), a play mark while paused, the skip button and the
next-episode card.

**Controls.** Under the timeline, left: "Previous episode", "Play" or "Pause", "Next
episode", the time, the chapter. Right: "Mute", "Volume", "Audio track" (with more than
one), "Subtitle track" (with "Show subtitles" and "Load external subtitle…",
`player_pick_subtitle`), the speed (0.75× to 2×), "Mini player", "Fullscreen". They stay
while the video is paused and hide, with the cursor, 3 s after the last pointer move or
key while it plays.

**Timeline.** The played part, the skip segments as bands, chapter marks. A pointer over
it shows the time, the chapter and the segment's name. Dragging seeks as it goes.

**Skip and next.** While a segment is on offer: "Skip intro", "Skip outro" or "Skip
recap". At the end of an episode, when another follows: "Next: Episode N in S", "Play
now", "Cancel" ([05](05-player.md#resume-watched-and-next-the-rules)).

**Under the stage** (not in fullscreen): the toggles "Auto Skip"
(`playback.auto_skip_intro`), "Auto Next" (`playback.auto_next`), "Lights off" (dims
everything but the stage) and "Shortcuts"; "Prev" and "Next"; a card with the episode's
title, synopsis, the file's facts and "Show page".

**Beside the stage** (not in fullscreen): "Episodes", the show's episodes on disk as a
list with frames or as a grid of numbers, in either order; a click plays that episode in
the running session. Below it "More like this" and "Related", which lead to show pages.

**Menu** (right click): "Play" or "Pause", "Stop"; "Playback" (previous, next, "Replay
episode", frame steps, "Jump", "Speed" 0.25× to 2×, "Loop episode", "A-B loop");
"Chapters"; "Audio" (track, volume, mute, delay); "Subtitles" (visibility, track, a file,
delay, size); "Video" (aspect ratio, zoom, rotation, "Deinterlace", "Hardware decoding",
"Take screenshot"); "View" ("Fullscreen", "Mini player", "Lights off", "Media info
overlay"); "Show page"; "Reveal file in folder".

**Media info** (`Ctrl+I`): resolution, codecs, frame rate, hardware decoding, dropped
frames, speed and delays, read again every 2 s.

**Fullscreen** is the window's: only the stage is drawn, with a header (back, title,
episode) that hides with the controls. Keys are in
[14](14-i18n-and-accessibility.md#keyboard-shortcuts); "Shortcuts", `?` and `F1` list
them.

**Leaving.** Back, Escape (which leaves fullscreen first) and "Mini player" go back in
the history; the session goes on in the [mini player](#mini-player). "Stop" ends it, and
the screen then reads "The player appears here." with "Back".

States: while a file loads the controls are shown and the timeline is off; there is no
spinner. An error of an in-window session is not shown on this screen.

### Mini player

While an in-window session runs and another screen is open, the video sits in the corner
of the shell: 320×180 px, 16 px from the right and the bottom. On hover or focus: the
title, "Expand player" (back to `/watch`), "Stop", "Previous episode", "Play" or "Pause",
"Next episode". A thin line shows the progress. A click toggles pause, a double click
expands.

## External playback

While a player outside the window runs (`mpv`, VLC, Syncplay or the user's own command),
the **now-playing bar** sits under the screen, on every screen of the shell.

| Session | The bar shows |
|---|---|
| Starting | A spinner, the title, "Finding the episode…" or "Loading the stream…", "Cancel" |
| mpv, under control | Title and "Episode N"; a seek slider with the segments marked; "Previous episode", "Play" or "Pause", "Next episode"; the time; "Skip intro" while on offer; "More controls"; "Stop" |
| "More controls" | "Mute" and "Volume", "Subtitles", "Speed" (0.5× to 2×), "Episodes" (the show page's list) |
| VLC, Syncplay, own command | Title, "Playing in <player>", "Stop". Nothing else can be known or done |
| mpv, connection lost | As the row above, with "Lost the connection to the player. Controls are unavailable for this episode." |
| Closed early | "Mark Episode N as watched?", "Yes", "No", for 30 s ([05](05-player.md#launch-only-back-ends-vlc-syncplay-custom)) |
| Countdown | "Next: Episode N in S", "Play now", "Cancel" |
| Error | The error's title and body; "Retry" where it can help; for `player.no_backend` the install command, "Open Tools" (the Players page) and "Play with…"; a button to dismiss |

During a range the title adds "Range A–B". The title is a link to the show page.

**"Play with…"** is a group in the show page's play menu and in each episode's menu. It
lists the players that are available, and the pick counts for that play only; the
default is `playback.default_backend`.

## Resume prompt

Asked before a play that begins with a click on an episode, when `playback.resume` is
"Ask", the episode has a saved position worth resuming, and the player is not the user's
own command (which cannot be told where to start).

```
  Show title, episode 5
  Resume from 12:04?
  Resumes by itself in 10 s.
                 [ Start over ]  [ Resume ]
```

"Resume" has the focus and is what happens after ten seconds. Closing the dialog plays
nothing. "Continue" buttons, History and the watchlist resume without asking; "Play from
the beginning" never asks.

## Watchlist

`/watchlist`. The shows on the user's lists (`library_list`).

- Tabs with counts: "Watching", "Planning", "Completed", "Paused", "Dropped".
- "Sort: …" ("Last watched", "Title", "Score", "Progress", "Date added"); "Grid" or
  "List"; "In my library only"; "Filter by title". These are kept while the app runs.
- Grid: poster cards with "5 / 12", "New episode", and a progress bar.
- List: rows with title, score, progress, "Started", "Finished".
- An entry's menu: "Play next episode", "Open show", "Score and dates…", "Remove from
  watchlist", and "Change status".

States: skeleton; error box with "Retry"; "Nothing here yet" with "Search"; "No show on
this list matches that title." with "Clear filter".

## History

`/history`. What was played, newest first (`history_list`, a hundred rows at a time),
under headings for each day: "Today", "Yesterday", then the date.

- A row: the time, the show, "Episode N", "M min". A click plays the episode from its
  saved position.
- A row's menu: "Open show", "Remove from history" (`history_remove`).
- "Clear…" asks what to forget (`history_clear`):

| Choice | Kept |
|---|---|
| "History list only" (preselected) | Watched episodes, resume positions, the watchlist, recent searches |
| "History, watched episodes and resume positions" | The watchlist with its counts, recent searches |
| "Recent searches" | History, watched episodes, the watchlist |
| "Everything above" | The watchlist |

States: skeleton rows; error box with "Retry"; "Episodes you watch appear here." with
"Search".

## Settings

`/settings/:page?`. A sidebar with "Filter settings…" (it filters the list of pages) and
nine pages in three groups; in the layout classes `xs` and `sm` a select above the page takes
its place. Without a page in the address, Library opens. The keys,
their types and defaults are in [09](09-settings.md).

There is no Save button: a change is written at once (`settings_set`), a text field when
it is left. A value the host refuses shows its reason under the row
(`app.setting_invalid`) and the control goes back. "Reset this page" (`settings_reset`)
is on the pages marked below; it asks first only where something hard to get back would
go, such as a proxy or the user's own command.

| Group | Page | Holds | Reset |
|---|---|---|---|
| Library & Watching | Library | Folders: "Add folder", "Scan folders", a switch and "Remove" for each. Scan on start-up, watch the folders, add shows to Watching, move finished shows to Completed, how far back "Continue watching" looks, notifications. "Export library" and "Import library" (`library_export`, `library_import`) | yes |
| | Playback | Default player, hardware decoding, pause when minimised, volume, speed. Languages of sound and subtitles, subtitle size, colour and outline. Resume, "Watched after", seek steps. Next episode and its countdown. AniSkip and the three automatic skips | yes |
| | Players | The players found, each with its path, version, "Ready" or "Not found", and "Use as default"; "Re-scan players". The in-window player: "Load user mpv.conf". mpv: program, the Flatpak switch, extra arguments, the three keys. VLC and Syncplay programs (`settings_choose_path`). The user's own player: name and command | yes |
| | Trackers | A card each for AniList and MyAnimeList: sign in (`trackers_begin_login`, `trackers_finish_login`), "Sync now" (`trackers_sync_now`), "Disconnect" (`trackers_disconnect`). Push after watching, sync scores, how often to pull. Conflicts, each with "Keep mine" and "Keep remote" (`trackers_conflict_resolve`) | yes |
| Interface | General | Language, theme, which title a show is listed under, text size, reduced motion. Start screen, remember searches. "Home rows": a switch for each row of [Home](#home), and buttons that move it up and down. Controller mode, steering external mpv with a controller, button glyphs | yes |
| System | Privacy | The table "Where Moonreel goes online": each host, when, and what it learns. "Clear…" for the history, as on the History screen | |
| | Advanced | Proxy, picture cache. Log level, "Show log" (`app_read_log`), "Open logs folder", "Export diagnostics" (`app_export_diagnostics`). "Clear image cache", "Clear metadata cache", "Reset all settings", "Delete all data" (`app_reset`), each after a question | yes |
| | Updates | The installed version and how it was installed; the state of an update with "Check now", "Install and restart" or "Open download page", "Skip this version", "What's new" ([12](12-updates.md)). Automatic checks, and which versions to look for | |
| | About | Version, "What's new", the source of this version, "Read the licence", "Report a problem", the disclaimer | |

"Delete all data" removes the watchlist, history, settings, caches and logs and closes
Moonreel. The media folders are never touched.

## First-run setup

`/setup`, until it is finished once. Three steps, each with "Back" and one main button;
Escape goes back a step.

| Step | Shows | Goes on when |
|---|---|---|
| 1. "Moonreel" | What Moonreel is; "Language"; the checkbox "I understand that Moonreel plays my local media files and fetches metadata from AniList and Kitsu."; "What does this mean?", which lists every host Moonreel contacts | The box is ticked: "Continue" (`setup_accept_notice`) |
| 2. "What Moonreel needs" | Two rows: "Video player" (mpv, VLC, Syncplay) and "Episode thumbnails" (ffmpeg, optional), each tool as found with its version, "Not found" or "Too old". For a missing one the install command of this system with "Copy", "Choose a file…" (`setup_choose_path`) and "Check again" (`setup_status`) | A player is there: "Continue" |
| 3. "Your anime folders" | "Add folder" and the folders added so far | Always: "Finish" starts a scan if there is a folder (`local_scan`), then `setup_finish` |

Nobody is contacted before step 1 is accepted
([13](13-legal-and-distribution.md#in-app-notices)). After "Finish" the app opens on
Home. Everything the setup sets can be changed later on the Players and Library pages.

## Controller mode

How the mode is entered and what each button does is in
[14](14-i18n-and-accessibility.md#input-modes). On screen it changes this:

- Text is larger, targets are taller (top bar items 48 px, list rows 56 px), poster
  cards wider.
- The focus ring is 3 px and shows on every focused element; a focused card grows by 4 %
  unless motion is reduced.
- A **hint bar** lies along the bottom edge: "A Select", "B Back", "Y Search", "LB/RB
  Switch tab", "Start Settings". It is the same on every screen, and Select hides it. The
  screen and the now-playing bar end above it.
- A on a text field opens the
  [on-screen keyboard](14-i18n-and-accessibility.md#on-screen-keyboard).

Routes and layouts stay the same: there is no second interface for the sofa.

## Shared states

| State | What the user sees |
|---|---|
| Loading | The skeleton of [Conventions](#conventions) |
| Empty | A sentence and one button, per screen above |
| A read failed | The error box, or one line over cached data |
| An action failed | A toast |
| Offline | The banner; cached data stays; a retry is the banner's "Retry" or a screen's own |
| The database is damaged | The storage screen of [Routes](#routes) |
| The database has a fault but opens | The blocking banner |
| No player can start | `player.no_backend` in the now-playing bar, with the install command and "Open Tools" |
| A scan runs | The indicator in the top bar and the line in My Library |
| An update is offered | The banner, a toast, and a dot on the Updates page in the settings |
| Back to a screen | Its scroll position, and each rail's, as they were |

## Window and OS behaviour

- **Size.** 1280×800 at first, 640×480 at the least. Size, place and the maximised state
  are kept between runs. The window is shown once its page has drawn.
- **One instance.** A second start brings the running window forward and ends. An address
  `moonreel://auth/…` given to it is passed to the page (`moonreel://auth/callback`):
  this is how a tracker's sign-in returns.
- **Closing the window** ends Moonreel, unless a player under its control runs
  ([G34](17-decisions.md)): then the window is hidden, the host goes on saving the
  position and playing the next episode, and Moonreel ends with the session. Starting it
  again meanwhile shows the window. A launch-only player does not keep Moonreel running.
- **`Ctrl+Q`** quits from anywhere, after pending settings are written.
- **Media keys** and the system's media controls steer a session under control
  ([05](05-player.md#os-media-controls)).
- **Notifications** of the system, when `notifications.new_episodes` is on: new files
  found by a scan, and a new episode of a show on the Watching list.
- **Dialogs for files and folders** are opened by the host, never by the page: the page
  cannot name a path ([03](03-architecture.md#security-model)).
- **Links** open in the user's browser (`app_open_external`), for a short list of hosts.
