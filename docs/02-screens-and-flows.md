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
- A badge is for the exception. What is true of a whole list is not said on each of its cards or
  rows: no drive badge in My Library, in the rows of Home that are on disk by their name and in
  Browse with "On disk only", no list mark in a row of Home whose shows are all on the same list,
  and no "Ready" at a player that was found.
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
| `/browse` | Browse: AniList's catalogue with its filters | Browse |
| `/discover`, `/search` | Go to `/browse` with the parameters they have | |
| `/schedule` | Schedule | Schedule |
| `/show/:anilistId` | Show page | |
| `/show/local/:groupId` | Show page of a folder without a match | |
| `/studio/:id`, `/staff/:id`, `/character/:id` | A studio, a person, a character, by AniList's number | |
| `/watchlist` | My List | My List |
| `/history` | History | History |
| `/notifications` | All notifications | "Show all" under the bell |
| `/stats` | Statistics | A button on History |
| `/profile` | Profile | The menu at the end, with an account |
| `/settings/:page?` | Settings | The menu at the end |
| `/watch` | The watch screen, outside the shell | |
| `/setup` | First-run setup, outside the shell | |
| `/dev/gallery` | Every component in its states; development builds only | |
| anything else | Goes to `/` | |

- While the setup is due, every path but `/setup` leads to it; afterwards `/setup` leads
  to `/`.
- At the first start of a run, `/` is replaced by the screen of `ui.start_screen`
  (`home`, `library`, `discover`, which opens Browse, or `watchlist`).
- A screen that throws is replaced, inside the shell, by the error's title and body with
  "Reload".
- If the database cannot be read (`storage.corrupt`, `storage.migration_failed`), one
  screen takes the place of the whole app: the error, "Restore backup" when a backup
  exists (`app_restore_backup`), "Start fresh" for a damaged database
  (`app_start_fresh`), "Export diagnostics" and "Quit".

## The shell

Every screen but `/watch` and `/setup` is drawn inside the shell.

```
   ◐   Home  My Library  Browse  Schedule  My List  History                           [ Search anime… ]  (!) (◯)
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
then the button of the search, the bell and the menu "Accounts and settings". The
menu leads to Settings, and to its page for the accounts at AniList and MyAnimeList. With an
account the menu begins with [Profile](#profile), and its button carries the picture of the AniList
account, else the first letter of the name. While a
list is syncing, its button carries a small turning mark.

**The bell** carries the number of unread notifications, "9+" from ten on, and opens a list of the
10 newest ([08](08-metadata-and-trackers.md#airing-and-notifications)). A row says what
happened and when. A click marks it as read and goes to the show, or to where something can be done:
Settings for a conflict, a sign-in or an update, My Library for files of several shows. "Mark all as
read" leaves the list open. Opening the list alone marks nothing. Empty: "Nothing new." and what
comes here.

With an AniList account the number on the bell counts what is unread there too, and AniList's own
notifications stand below, under "AniList": an episode, a show that was added to a
series of the list, a changed entry, a follower, a like. They are asked for when the bell opens, and
AniList takes them for read by that. A row opens the show, or the page at AniList. The 10 rows are then
shared, five for each, and a list with fewer leaves its room to the other.

"Show all" leads to [the page with all of them](#notifications).

The bar is clear over the picture at the top of Home and of a show, and solid everywhere
else, and as soon as the page has scrolled. By the
[layout class](../DESIGN.md#layout-classes) it shows:

| Class | Pages |
|---|---|
| `xs` | One menu, "Menu", with all six |
| `sm` | Icons, and the label of the current page |
| `md` and wider | Icons with labels |

What shows no words has them as a tooltip or as its name. The pages have one order
(`src/app/pages.ts`), and `Ctrl+1` … `Ctrl+6` and LB/RB go by it.

**Scan mark.** While a scan has run for more than a second, a small turning mark lies on the icon of
My Library (`moonreel://library/scan-progress`). It takes no room, so nothing moves. A shorter scan,
which most are, is not shown.

**Search.** "Search anime…" in the bar, `Ctrl+K`, `/` and controller Y open the
[search](#search) over the screen that is there.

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

**Toasts.** Bottom centre, above the now-playing bar, three at most, stacked until the pointer or
the focus is on them. Five seconds; ten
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
| "Top 10 this week" | Posters with their place as a large numeral | `/browse` |
| "Airing today from your list" | Posters with "Ep N in 2 hours" or "Ep N aired" | `/schedule` |
| "Because you watched <show>", up to two | Posters | |
| "Recommended for you", with an AniList account | Posters | |
| "Suggested by MyAnimeList", with an account there | Posters | |
| "Ready to start" | Posters: planned, and on disk | |
| "Favourites on disk", with an AniList account | Posters | |
| "This season" | Posters with when the next episode airs | `/browse?year=…&season=…` |
| The three genres watched most, each by its name | Posters | `/browse?genre=…` |
| "Finish the franchise" | Posters: sequels of what was completed | |
| "Popular" | Posters | `/browse?sort=popularity` |
| "Coming next season" | Posters with when they start | `/browse?year=…&season=…` |
| "Watch again" | Posters | |
| Each collection of the user's, by its name | Posters | |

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
- **A card's menu:** "Play episode N", "Play next" and "Add to queue" for the same episode while
  something plays, "Open show", "More info", "Mark episode N as watched",
  "Remove from Continue watching" (`history_hide_continue`), and the five list statuses.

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
- **While a scan runs** for more than a second, a spinner in the line of "N shows", which moves nothing, and: "Scanning folders for anime files…", then
  "Found N files across M folders — matching with AniList…".
- **Folders.** "N shows", "M episodes" and the size of all, and "Clean up N missing" when files
  are gone from the disk (`local_purge_missing`). Below, each folder with its size and its count of
  files, "Not scanned" where it is switched off, and a button that removes it at once
  (`local_root_remove`: the folder leaves the library, the files stay).
- **Tabs.** "Shows", "Disk use", "Unmatched (N)".

**"Shows"** (`local_shows`).

- **Filters.** "Filter your library…" over the three titles; "Format"; "Watched" ("Not started",
  "Started", "Finished"); "Folder"; "Resolution"; "Dual audio"; "Incomplete", which is a show with
  fewer files than episodes that are out. A filter with nothing to choose between is not there.
- **Sort.** "Recently added", "Title", "Score", "Year", "Episodes", "Size".
- **Grid.** The poster cards of Home, with their preview, menu and quick view.
- **Table.** Title, episodes on disk of those that are out, size, and the day the last file was added.

The filters, the sort and the view are kept while the app runs.

**"Disk use"** has a bar for each folder, as its part of all, and a grid of the shows, the largest
first. They are the cards of "Shows" with the size and a bar below, as long as its part of the
largest, then "Open folder", which shows the first file in its folder (`local_reveal_file`), and a
button for the card's menu.

**"Unmatched"** has a grid with a card for each group that has no match or needs a look
([04](04-local-library.md#4-match)): the parsed title, the season, part and kind that the folder names,
the path where it says more than the title, and "Match". Its picture is the middle of a frame of the group's first episode, and the title where there is
none. One that needs a look says "Probably …" with the show it is taken for, and has "Confirm" in the place of "Match", which settles that.
A press on the card opens the group's own page (`/show/local/:id`). A button beside "Match" opens the
card's menu: "Match" or "Choose another show", "Play first episode", "Show episodes" and "Open folder".
"Match" opens the dialog "Match “…”", which searches AniList for the parsed title and then
for what is typed (`catalog_search_metadata`). A press on a show settles it (`local_group_match`).
The other folders of the same title are then searched for by the same words, until the tab is left.
Afterwards the focus is on the card, or on the one that has taken its place.

States: without folders "No folder yet. Add the one with your anime: Moonreel only reads
it." with "Add folder"; skeletons in the shape of each tab; an error box with
"Retry"; "No local anime match your current filter." with "Clear filters"; "No files yet. Scan your
folders to see what takes up space."; "Everything in your library is matched to AniList."

## Browse

`/browse`. AniList's catalogue (`catalog_discover`), without anything chosen what is trending.

- **The line above the grid.** The text field "Title…", which is searched for 300 ms after the
  last key; Enter also keeps the words as a recent search. Then "Genre", "Year", "Season" and
  "Format", which are left out at `xs` and `sm`, "Sort", and "More filters".
- **"More filters"** opens a drawer with all of them, each acting at once: on disk only, in my
  list or not, genres, year, season, format, status, score, episodes, episode length, what it
  was made from, country, and the tags by their category or by a name that is typed. The genres
  and tags are those AniList has (`catalog_filters`).
- **What is set** stands below as chips, each with a button that removes it, and "Clear all",
  which leaves the words and the order as they are. A studio is such a chip too, with "About <name>", which leads to its page.
- **Sort.** "Trending", "Most popular", "Highest rated", "Newest", "Title". While there are words
  also "Best match", which is then the order without a choice.
- **Results.** The number of shows ("More than N shows" while there are more), and a grid of
  poster cards with the preview, the quick view and the menu they have on Home; or, with "List",
  rows with format, year, episodes and score, the status on My List and the drive badge.
  The next page is asked for near the end of the last one.
- **"Exact match"**, while there are words, keeps the shows on the first page whose title is
  those words. It starts as the setting `search.exact` says.

All of it is in the address, so Back from a show finds the same results at the same place, and a
link can lead to any of them. A filter takes the place of the one before in the history.

| Parameter | Value |
|---|---|
| `q`, `exact` | The words; `yes` or `no` |
| `genre`, `tag`, `format`, `status`, `source` | AniList's word, once for each |
| `year`, `season`, `country` | `2026`, `WINTER`, `JP` |
| `score`, `episodes`, `minutes` | `60-90`, `12-` or `-30` |
| `studio` | Its AniList ID and its name, `44-Name` |
| `disk`, `list` | `yes`; `yes` or `no` |
| `sort` | `trending`, `popularity`, `score`, `newest`, `title` |
| `view` | `list` |

States: skeleton cards; while a filter changes, the shows of before, dimmed; the error box with
"Retry", also below the shows when only the next page failed; "No shows fit these filters." with
"Clear all", and for words "Check the spelling or try the Japanese title."

## Search

A field that lies over the screen, with what it finds below it. It begins empty each time.

- **Before anything is typed:** "Recent searches", each to be searched again or removed
  (`history_forget_search`), and "Clear all" (`history_clear('searches')`, after a question).
  With none, a sentence on what can be typed.
- **While typing** the results stand in groups. A group with nothing in it is left out, and a
  show is in the first one it belongs to.

| Group | Holds | From |
|---|---|---|
| "On disk", "In your list" | Up to six shows each, by any of their titles | `catalog_search_own`, at every key |
| "AniList" | Up to six other shows, and "All results for “<query>”" | `catalog_search`, 250 ms after the last key and from two letters on |
| "Studios and people" | Each leads to [its page](#studio-staff-and-character) | The same request |
| "Pages and actions" | The pages of the bar, "Accounts", "Settings", "Add folder", "Scan folders" | The names of these |

- **Enter** in the field goes to Browse with the words. Up and Down go through the results.
- Enter, and a result that is picked, keep the words as a recent search
  (`history_record_search`).

States: skeleton rows under "AniList"; the reason in one line there when AniList cannot be asked,
with the other groups as they are; "N results" or "No results for “<query>”." for screen readers.

## Schedule

`/schedule`. What airs in one week, Monday to Sunday, in the time zone of the computer
(`catalog_schedule`).

- "Previous week", "Next week", the dates of the week, and "This week" while another one is shown.
- "My shows only" leaves the shows that are on a list or have files here.
- Where the content is as wide as the layout class `lg`, seven columns. Below that, one day with
  tabs for the seven, which begins with today and has a small poster beside each entry.
- An entry: its time, the title and the episode. Today's say how long they still take. An icon marks
  what is on My List, which the tooltip names, and one what is on disk. What has aired is quieter. A
  press opens the show page.
- Today is tinted and says "Today".

States: skeletons in every day; an error box with "Retry"; "Nothing airs." or, with the switch on,
"Nothing of yours airs." in a day without entries.

## Show page

`/show/:anilistId`, and `/show/local/:groupId` for a folder of the library without a match.
Once that folder has one, the address leads to the show.

Data: `catalog_show` (cached, asked again when stale), `local_show_files` and
`catalog_episode_metadata`, or `local_group_files` for a folder. The tabs ask for nothing more,
except `catalog_cast` for the voices, and `trackers_show` with an AniList account.

```
 ┌ wide picture, to the edges of the window and under the bar ──────────────────┐
 │  Title                                                                       │
 │  Native title                                                                │
 │  TV   2023   Finished   28 episodes   24 min   ★ 91%                         │
 │  [ 12 episodes on disk ]   Episode 13 airs in 2 days                         │
 │  Synopsis, three lines …                                                     │
 │  [ ▶ Continue Ep 5 ] ▾   [ Watching ▾ ]   [ Trailer ]   ⋯                    │
 └──────────────────────────────────────────────────────────────────────────────┘
  Episodes   More like this   Details   Cast and staff   Related   Reviews
  ─────────
  [ Other seasons ▾ ]   Select   Unwatched only
   ▣  ✓  1   Title                                              24 min   ⋮
             Two lines about it
             1080p   Dual Audio
   ▣     2   Title                                              24 min   ⋮
             Not on this computer
```

**Header.** Title; the native title; format, year, status, episode count, length and score as
a percentage; how much is on disk; "Episode N airs in 2 days" for a show on air; the start of
the synopsis; "Last updated …" only when the cache is old and AniList could not be asked. A
show without a wide picture has its poster beside these. "Check match" when the match is in
doubt opens ["Wrong show?"](#wrong-show).

**Play button.**

| Label | Plays |
|---|---|
| "Continue Ep N" | The episode played last, if it was left part-way; else the first unwatched one after the furthest watched |
| "Play Ep N" | The first episode, when nothing is watched |
| "Watch again" | The first episode from the beginning, when all are watched |
| "Play", disabled | Nothing: no files |

Its arrow, "More ways to play": "Play from the beginning"; "Shuffle", all episodes on disk in an
order of chance ([05](05-player.md#the-queue)); "Play a range…" (two fields,
from and to). Both need a player that can be controlled, else a note says which player can. Then "Play with…", the players that are available, for this play only.

On a folder without a match "Match to AniList" is the gold button before it, and opens
["Wrong show?"](#wrong-show). It cannot play a range.

**List button.** "Add to My List", or the status. Its menu: "Watching",
"Planning", "Completed", "Rewatching", "Paused", "Dropped" (`library_set_entry`), "Edit list
entry…", which opens the [list editor](#list-editor), and "Remove from My List".

- "Remove from My List?" has the checkbox "Also forget watched episodes and resume
  positions", and with an account connected "Also remove it from AniList" (or MyAnimeList, or
  both). Both begin empty (`library_remove`).

**"Trailer"** opens the trailer in the browser. It is there when AniList names one on YouTube or
Dailymotion.

**"More".** "Open on AniList", "Open on MyAnimeList" where its ID there is known, "Refresh", "Wrong show?", "Copy title"; and "Forget tracks and
speed", where the show has [its own](05-player.md#what-is-kept-for-a-show).

**Tabs.** The one that is open is in the address (`?tab=`), and choosing another adds nothing to
the history. Only the episodes are loaded with the page. A tab without anything in it is left
out, so a folder without a match has the episodes, and the extras if there are any.

**Episodes.** Those with a file, and those that are out by AniList's count. The ones without a
file are muted, say "Not on this computer" and cannot be played, but can be marked.

- "Other seasons" is a menu of the shows of the same story, with the kind of each and how much of
  it is on disk.
- A row: a frame of the file with a bar when left part-way, a tick when watched, the number, title,
  two lines of synopsis, "12:04 of 23:40", the file's facts ("2 cuts", "1080p", "Dual Audio") and
  the usual length.
- A click plays the episode. This is the play that may ask about
  [resuming](#resume-prompt).
- A row's menu: "Play", "Play from the beginning", "Play next" and "Add to queue" while something
  plays ([05](05-player.md#the-queue)), the cuts when an episode has several
  files, "Mark as watched" or "Mark as unwatched", "Mark all up to here as watched"
  (`progress_set`), "Play with…", "Reveal in folder". Without a file only the marks.
- "Select" turns the rows into checkboxes, with "Mark watched" and "Mark unwatched" for
  the chosen ones. "Unwatched only" hides the watched.
- Over 100 episodes: tabs "1–100", "101–200", … (a list to choose from above 12 of them) and a
  field "Jump to episode".
- When episodes on disk before the furthest watched one are unmarked, a line offers: "Mark
  episodes 3–7 as watched too?"

In place of the list: skeleton rows; "Starts on <date>" for a show that has not begun. With
nothing on disk "No local video files matched to this show yet." with "Manage folders" stands
above it.

**The heart**, only with an AniList account, stands beside "Trailer": whether the show is a favourite
there, and a press turns that round. It is also in the preview of a card, and on the page of a
studio, a person and a character.

**More like this.** What AniList's users recommend, as cards with the drive badge. With an AniList
account the menu of a card has "As a recommendation": "Good match", "Bad match" or "No vote".

**Details.** The full synopsis; rankings; how many gave each score and have it on each list; tags,
with spoilers behind "Show spoiler tags (N)"; the pages AniList names for it, which open in the
browser (`catalog_open_link`). Beside them the facts (format, dates, season, studios, producers,
source, genres, the three titles, the first file's quality). Genres and tags lead to
[Browse](#browse), studios to [their page](#studio-staff-and-character). With a MyAnimeList account the facts have its score, rank and
popularity too (`trackers_mal_show`). With an AniList account, "People you follow" says
on which list each of them has the show and with what score; a press opens their page. In a narrow window the facts come first and are folded.

**Cast and staff.** The characters with their voices, in a language that is chosen, and the staff.
Each leads to [their page](#studio-staff-and-character).

**Related.** Every relation AniList names, as cards with the kind ("Prequel", "Side story", …)
and the drive badge.

**Reviews.** The heads of up to five reviews, each opening on AniList.

**Extras & Specials.** The files of kind `extra`, each with "Play" and "Reveal in
folder".

States: a header skeleton; an error box under the header (without "Retry" for a show
AniList does not have, and for a rate limit, which is tried again by itself); with a
cache, the page as cached.

### Wrong show?

A dialog, "Is this the right show?", that changes which AniList entry a show is.

- It says what the show is matched to now, or "No AniList entry yet".
- For a show without a folder in the library, which has nothing that could be given to another
  entry ([08](08-metadata-and-trackers.md#wrong-show)):
  "Moonreel cannot give this show another AniList entry yet.", and nothing to choose.
- "Title on AniList" and "Search" (`catalog_search_metadata`); the results are a list to
  pick from, the current one marked "Current match".
- "Save" sends `catalog_rematch`. If the show has a list entry or watched episodes, a
  second step says first that they stay with this show, or, for one of version 0.1, that they
  move to the new entry with the match.
- Afterwards the page is that of the new show.

It also opens when a list or mark action is asked of a show without an AniList ID:
nothing is kept for a show that has no match.

## Studio, staff and character

`/studio/:id`, `/staff/:id` and `/character/:id` (`catalog_studio`, `catalog_staff`,
`catalog_character`). Each has a head, and below it a grid of poster cards as on Browse, by "Most
popular" or "Newest" (`?sort=newest`). The next page is asked for near the end of the last one.

- **All three:** the name, and "Open on AniList".
- **A studio:** whether it animates or produces, and "Filter in Browse", which leads to Browse with
  the studio set.
- **Somebody:** a portrait, the native name, what they do and AniList's text about them, of which a
  long one is folded. The shows are in two tabs, "Voice roles" and "Other work" (`?part=work`); a
  card names the characters or the work in the place of its facts.
- **A character:** the same head; everyone who speaks it, with the language, each leading to their
  page; the shows, each with how large the part is.

A show that AniList marks as adult is left out, as everywhere. States: skeletons in the shape of
the page; the error box, without "Retry" where AniList has no such page; the same box below the
shows when only the next page failed.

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

**Failure.** When the session ends in an error, the bar of
[external playback](#external-playback) takes the place of the controls, at the foot of the
stage: what went wrong, "Retry" where it can help, "Play with…" and a button to dismiss it.
With the mini player open it stands at the foot of the window instead.

**Controls.** Under the timeline, left: "Previous episode", "Play" or "Pause", "Next
episode", the time, the chapter. Right: "Mute", "Volume", "Audio track" (with more than
one), "Subtitle track" (with "Show subtitles" and "Load external subtitle…",
`player_pick_subtitle`), the speed (0.75× to 2×), "Sleep timer", "Mini player", "Fullscreen". They stay
while the video is paused. While it plays they hide, with the cursor, 200 ms after the last move
of the pointer and 1.5 s after a key, but not while the pointer rests on them, a slider is
dragged or one of their menus is open.

**Timeline.** The played part, the skip segments as bands, chapter marks. A pointer over
it shows the time, the chapter and the segment's name. Dragging seeks as it goes.

**Skip and next.** While a segment is on offer: "Skip intro", "Skip outro" or "Skip
recap". At the end of an episode, when another follows, a small card "Up next": its frame,
"Starts in N seconds", the episode and its title (for one from the queue, its show), "Play now",
"Cancel" ([05](05-player.md#resume-watched-and-next-the-rules)).

**Sleep timer.** "Off", "After this episode", or 15 to 90 minutes. While it is on, the button says
what is left ([05](05-player.md#the-sleep-timer)).

**After the last episode.** When a session ends that nobody stopped, the page says so and offers one
thing to play: the next episode, where it did not start by itself; else the next season, if it is on
disk; after the sleep timer the episode it stopped, from there. With none of them, three shows that
AniList's users recommend, those on disk first. "Rate it" opens the [list editor](#list-editor) for a show on My
List, and "Show page" leads there.

**Under the stage** (not in fullscreen): the toggles "Auto Skip"
(`playback.auto_skip_intro`), "Auto Next" (`playback.auto_next`), "Lights off" (dims
everything but the stage) and "Shortcuts"; "Prev" and "Next"; a card with the episode's
title, synopsis, the file's facts and "Show page".

**Beside the stage** (not in fullscreen; under it where the page is narrower than class `md`):
"Queue", while anything waits in it, with "Clear", and each entry to play or to remove. "Episodes",
the show's episodes on disk as a list with frames or as a grid of numbers, in either order; a click
plays that episode in the running session. Where other seasons are on disk, a list above it chooses
one, and a click then starts that show. An episode's menu has "Play", "Play next" and "Add to queue". Below it "More like this" and "Related", which lead to show pages.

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
the history, and fullscreen ends unless the app had it before; the session goes on in the [mini player](#mini-player). "Stop" ends it, and
the screen then reads "The player appears here." with "Back".

States: while a file loads the controls are shown and the timeline is off; there is no
spinner. After an error the stage holds the bar with what went wrong, "Retry" and "Dismiss" in
place of the controls.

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
| Starting | A spinner, the title, "Finding the episode…" or "Loading the episode…", "Cancel" |
| mpv, under control | Title and "Episode N"; a seek slider with the segments marked; "Previous episode", "Play" or "Pause", "Next episode"; the time; "Skip intro" while on offer; "More controls"; "Stop" |
| "More controls" | "Mute" and "Volume", "Subtitles", "Speed" (0.5× to 2×), "Sleep timer", "Episodes" (the show page's list) |
| VLC, Syncplay, own command | Title, "Playing in <player>", "Stop". Nothing else can be known or done |
| mpv, connection lost | As the row above, with "Lost the connection to the player. Controls are unavailable for this episode." |
| Closed early | "Mark Episode N as watched?", "Yes", "No", for 30 s ([05](05-player.md#launch-only-back-ends-vlc-syncplay-custom)) |
| Countdown | "Next: Episode N in S" (with its show, for one from the queue), "Play now", "Cancel" |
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
nothing. "Continue" buttons, History and My List resume without asking; "Play from
the beginning" never asks.

"Watch again?" comes before all of this when the show is completed, whatever began the play.
"Watch again" puts it on Rewatching, which begins at the first episode, and plays; "Just this
episode" only plays, and is not asked again of that show until the app is closed. Reading a
folder in order does not ask.

## My List

`/watchlist`. The shows on the user's lists (`library_list`).

- Tabs with counts: "Watching", "Planning", "Completed", "Rewatching", "Paused", "Dropped", then
  each collection by its name. "New collection" makes an empty one (`library_add_collection`).
  On the tab of one stands "Delete collection", which asks first and leaves the shows on their
  lists (`library_delete_collection`).
- Scores are written the way of the account ([08](08-metadata-and-trackers.md#status-and-score-mapping)).
- "Sort: …" ("Last watched", "Title", "Score", "Progress", "Date added"); "Grid", "List" or
  "Table"; "On disk"; "Filter by title". These are kept while the app runs.
- Grid: poster cards with "5 / 12", "New episode", a progress bar, the preview and the quick view.
- List: rows with title, score, progress, "Started", "Finished".
- Table: rows with a small poster, title, score, progress and format, and "+1", which marks the next
  episode as watched.
- An entry's menu: "Play next episode", "Open show", "Edit list entry…", "Remove from
  My List", and "Change status".
- "Select" turns the shows into rows with checkboxes, whichever view is chosen, and brings a bar with
  "N selected", "Select all", "Move to" (`library_set_statuses`), "Remove" (`library_remove_many`,
  after asking) and "Done". Removing keeps watched episodes, resume positions and the entries on
  connected trackers.

States: skeleton; error box with "Retry"; "Nothing here yet" with "Search"; "No show on
this list matches." with "Clear filters".

## List editor

One dialog for all that is kept of a show on a list (`library_entry`, `library_set_entry`). It
opens over the page from the menu of any card or row, the list button of the show page, the
quick view and "Rate it". For a show on no list it is called "Add to My List" and begins with
Planning.

- "Status", "Episodes watched" with "+1". One more begins the show, with today as the day it was
  started; the last one completes it, with today as the day it was finished, or counts a rewatch.
  Choosing "Rewatching" sets the count to 0, and choosing something else after all takes that back.
- "Score", or "No score": a slider from 1 to 100, to 10 by tenths, by whole or by half points, five
  stars or three faces, as the account has it. The parts AniList keeps of a score are shown and not
  changed.
- "Started", "Finished", "Times rewatched".
- "Notes", with a line that says whether they are sent.
- "Collections": a checkbox for each, and a field for a new one.
- With AniList connected: "Private" and "Hide from the status lists". With MyAnimeList connected:
  "Priority" and "Tags".
- "Remove from My List", which asks as on the show page.

Only what was touched is sent. A field that cannot be read says so and keeps the dialog open, as
does a save that failed.

When the last episode of a show was watched and it has no score, a toast says "You finished <show>."
with "Rate it". It never opens a dialog by itself.

## History

`/history`. What was played, newest first (`history_list`, a hundred rows at a time),
under headings for each day: "Today", "Yesterday", then the date.

- A row: a frame of the episode, or its number where there is no file, with a bar when it was left
  midway; the show, "Episode N", "M min left" or "Watched", the time and how long it was watched.
- A click resumes what was left midway, or plays the episode again. Where the file is gone, the row
  says "Not on this computer" and a click opens the show.
- A row's menu: "Resume" or "Watch again", "Open show", "Remove from history" (`history_remove`).
- "Clear…" asks what to forget (`history_clear`):

| Choice | Kept |
|---|---|
| "History list only" (preselected) | Watched episodes, resume positions, the lists, recent searches |
| "History, watched episodes and resume positions" | The lists with their counts, recent searches |
| "Recent searches" | History, watched episodes, the lists |
| "Everything above" | The lists |

"Statistics" leads to [the sums over it](#statistics).

States: skeleton rows; error box with "Retry"; "Episodes you watch appear here." with
"Search".

## Notifications

`/notifications`. Everything the [bell](#the-shell) lists the newest of, 20 rows on a page, with the page
numbers below. With an AniList account there are two tabs, "Moonreel" and "AniList"; AniList's are
asked for when that tab opens. The tab and the page are in the address (`tab`, `page`), so Back
returns to them, and a page beyond the last shows the last.

- Moonreel keeps its own for 90 days, at most 200 (`notifications_list`). "Mark all as read" is there
  while one is unread.
- Of AniList's there are the 30 newest (`trackers_notifications`). "Open on AniList" leads to the rest.
- The rows do what they do under the bell.

States: skeleton rows; error box with "Retry"; what comes here, and "Nothing new on AniList.".

## Statistics

`/stats`. Sums over the history on this computer (`stats_overview`); nothing is asked of a tracker.

- A switch: "30 days", "12 months" (at first) or "All time". The choice is in the address as `range`.
- Four numbers: time watched, episodes and of how many shows, shows finished, and the days in a row
  with the longest row there was. A row of days goes on until a whole day has passed without
  watching. It is counted over everything, as is the longest.
- "The last year": a cell for each day of 53 weeks, in five shades from nothing to more than two
  hours. A sentence above it says on how many days something was watched, and on which most.
- "Most watched", ten shows, each a way to its page. Then bars for genres, studios, formats and
  release years, by the time that went to them, ten of each at most. A show counts in full for each
  of its genres and studios. What nothing is known of is left out.
- "Your scores": how many shows of the whole list have each score. One between two tens counts
  for the higher.

A flagged show counts in the time and is named nowhere.

States: skeleton; error box with "Retry"; "Nothing was watched in this time." below the zeros of a
time span; without any history and scores, "What you watch here is counted here. It stays on this
computer." with "Open My Library".

## Profile

`/profile`. The accounts at AniList (`trackers_profile`) and MyAnimeList (`trackers_mal_profile`), each asked
for at most once an hour. An AniList account has its head and three tabs below it, `?tab=activity` and
`?tab=following` in the address. The first, "Overview", has all but the head:

- **Head:** the wide picture, the picture and the name of the account, since when it is there, and
  "Open on AniList".
- **Four numbers** of AniList: shows, episodes, time and mean score, each with the number of this
  computer below it (`stats_overview`).
- **Bars** by format, list, score, number of episodes, year, genre and tag, and the studios, voice
  actors and staff with the most shows, who lead to their pages. Ten of each at most.
- **Favourites:** a row of shows, then characters, people and studios. They are kept on this computer
  and stand there without a connection too.

**MyAnimeList** comes last: shows, episodes, time, mean score, how many shows are on each list, and "Open on
MyAnimeList". Where it is the only account, its name is the head of the page,
and there are no tabs.

**"Activity"** (`trackers_activity`): what the user and those they follow did with their lists, the newest first
and without an end. A row has the picture and the name, the show, "Watched episode 7", "Completed it" or the like, and
how long ago; it leads to the show. Beside it are a heart with the number of likes (`trackers_like`) and "Open on
AniList", which is where replies are read and written.

**"Following"** (`trackers_following`): the people the user follows, by name. Each opens on AniList.

Both are asked for when their tab opens, and never by themselves. Coming back within five minutes finds them as
they were.

States: skeletons below the head; the error box in the place of the numbers; without an account
"Connect AniList or MyAnimeList to see your statistics here." with "Open Accounts".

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
| Library and watching | Library | Folders: "Add folder", "Scan folders", a switch and "Remove" for each. Scan on start-up, watch the folders, add shows to Watching, move finished shows to Completed, how far back "Continue watching" looks, notifications. "Export library" and "Import library" (`library_export`, `library_import`) | yes |
| | Playback | Default player, hardware decoding, pause when minimised, volume, speed. Languages of sound and subtitles, subtitle size, colour and outline. Resume, "Watched after", seek steps. Next episode and its countdown. AniSkip and the three automatic skips | yes |
| | Players | The players found, each with its path, version, "Not found" where it is missing, "Default" at the default one, and "Use as default"; "Re-scan players". The in-window player: "Load user mpv.conf". mpv: program, the Flatpak switch, extra arguments, the three keys. VLC and Syncplay programs (`settings_choose_path`). The user's own player: name and command | yes |
| | Trackers | A card each for AniList and MyAnimeList: "Sign in with …" opens the browser (`trackers_begin_login`), and the card waits for it with "Cancel" and a way to paste the answer (`trackers_finish_login`). "Use my own client ID" opens a field and the redirect addresses to register; it is open where no client is built in, and where the service has taken back the one that was used ([08](08-metadata-and-trackers.md#sign-in-flow-in-the-app)). After a sign-in: how many shows are only here, only there, the same and different (`trackers_compare`), "Merge the lists" and "Not now" ([08](08-metadata-and-trackers.md#the-first-sync)). From 14 days before a sign-in ends, its date and the sign-in button again. The card of MyAnimeList says in a line what its service does not let other apps have. Then "Sync now" (`trackers_sync_now`), "Disconnect" (`trackers_disconnect`). When it was synced last or how far a sync is, how many shows wait to be sent, why the last sync failed, and the first five shows that did not sync with the reason, the next try and "Retry" (`trackers_retry`) ([08](08-metadata-and-trackers.md#what-waits)). Push after watching, sync scores, sync notes, whose scores are written (with both connected), how often to pull. Conflicts, each as a table of the fields that differ with both sides, "Keep mine" and "Keep AniList's" (`trackers_conflict_resolve`). "Not on MyAnimeList" and "Not on AniList": the shows of the lists that have no entry on a tracker (`trackers_missing`) | yes |
| Interface | General | Language, theme, which title a show is listed under, text size, reduced motion. Start screen, remember searches. "Home rows": a switch for each row of [Home](#home), and buttons that move it up and down. Controller mode, steering external mpv with a controller, button glyphs | yes |
| System | Privacy | The table "Where Moonreel goes online": each host, when, and what it learns. "Clear…" for the history, as on the History screen | |
| | Advanced | Proxy, picture cache. Log level, "Show log" (`app_read_log`), "Open logs folder", "Export diagnostics" (`app_export_diagnostics`). "Clear image cache", "Clear metadata cache", "Reset all settings", "Delete all data" (`app_reset`), each after a question | yes |
| | Updates | The installed version; the state of an update with "Check now", "Install and restart" or "Open download page", "Skip this version", "What's new" ([12](12-updates.md)). Automatic checks, and which versions to look for. "What's new": the newest entry of the changelog open, each older one behind its version | |
| | About | Version, "What's new", the source of this version, "Read the licence", "Report a problem", the disclaimer | |

"Delete all data" removes the lists, history, settings, caches and logs and closes
Moonreel. The media folders are never touched.

## First-run setup

`/setup`, until it is finished once. Three steps, or four where Moonreel has a client at a tracker, each with "Back" and one main button;
Escape goes back a step.

| Step | Shows | Goes on when |
|---|---|---|
| 1. "Moonreel" | What Moonreel is; "Language"; the checkbox "I understand that Moonreel plays my local media files and fetches metadata from AniList and Kitsu."; "What does this mean?", which lists every host Moonreel contacts | The box is ticked: "Continue" (`setup_accept_notice`) |
| 2. "What Moonreel needs" | Two rows: "Video player" (mpv, VLC, Syncplay) and "Episode thumbnails" (ffmpeg, optional), each tool as found with its version, "Not found" or "Too old". For a missing one the install command of this system with "Copy", "Choose a file…" (`setup_choose_path`) and "Check again" (`setup_status`) | A player is there: "Continue" |
| 3. "Your anime folders" | "Add folder" and the folders added so far | Always: "Continue", or "Finish" where it is the last |
| 4. "Connect an account" | A card for each tracker with a built-in client, with "Sign in with …" as on the Trackers page. No comparison and no sync: it says where they are | Always: "Finish" |

"Finish" is `setup_finish`, and then a scan if there is a folder (`local_scan`).

Nobody is contacted before step 1 is accepted
([13](13-legal-and-distribution.md#in-app-notices)). After "Finish" the app opens on
Home. Everything the setup sets can be changed later on the Players, Library and Trackers pages.

## Controller mode

How the mode is entered and what each button does is in
[14](14-i18n-and-accessibility.md#input-modes). On screen it changes this:

- Text is larger, targets are taller (top bar items 48 px, list rows 56 px), poster
  cards wider.
- The focus ring is 3 px and shows on every focused element; a focused card grows by 4 %
  unless motion is reduced.
- A **hint bar** lies along the bottom edge and names what the buttons do where the focus is, with
  the signs of the controller in use: on a card "A Select", "B Back", "X Edit entry", "Y Search",
  "Start Menu"; on a page of the top bar also "LB RB Switch tab"; "A Type" on a field; "B Close"
  in a dialog; and on the watch screen what steers the player. Select hides it. The screen and the
  now-playing bar end above it.
- The **billboard** of [Home](#home) is 44 % of the height of the content, and shows the show of the
  card that has had the focus for 300 ms, as long as at least half of it is seen. Moving to its
  buttons keeps that show, so what is seen can be played. Nothing is read out for the change.
- Screens return to their very top when the focus comes back to what fits there with it.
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
  `moonreel://auth/…` given to it finishes a tracker's sign-in
  ([08](08-metadata-and-trackers.md#sign-in-flow-in-the-app)).
- **Closing the window** ends Moonreel, and with it a video that plays in the window; its
  position is saved. Only while mpv runs in a window of its own under Moonreel's control
  ([G34](17-decisions.md)) does it go on: then the window is hidden, the host goes on saving the
  position and playing the next episode, and Moonreel ends with the session. Starting it
  again meanwhile shows the window. A launch-only player does not keep Moonreel running.
- **`Ctrl+Q`** quits from anywhere, after pending settings are written.
- **Media keys** and the system's media controls steer a session under control
  ([05](05-player.md#os-media-controls)).
- **Notifications** of the system, when `notifications.new_episodes` is on: new files
  found by a scan, and a new episode of a show on the Watching list.
- **Dialogs for files and folders** are opened by the host, never by the page: the page
  cannot name a path ([03](03-architecture.md#security-model)).
- **Links** open in the user's browser: `app_open_external` for a short list of hosts, `catalog_open_link` for
  the pages that AniList names for a show.
