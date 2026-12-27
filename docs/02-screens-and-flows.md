# 2. Screens and flows

Every screen, what is on it, what each control does, and what it looks like in every
state. Sketches are text; exact sizes, colours and type come from
[`DESIGN.md`](../DESIGN.md). Wording in sketches is the English source text; real strings
live in the translation files ([14](14-i18n-and-accessibility.md)).

## Conventions

- **Window:** default 1280×800, minimum 960×600. All layouts must work at 1280×800 (Steam
  Deck) with nothing cut off.
- **Input modes:** pointer, keyboard, controller. A screen is not done until it works in
  all three. Controller mode enlarges targets and shows a hint bar
  ([controller mode](#controller-mode)).
- **Titles** are shown in the user's title language (`ui.title_language`), falling back
  in the order English → romaji → native.
- **Loading** is shown with skeleton shapes in the layout of the real content, never a
  full-screen spinner. Anything that takes over 400 ms shows a skeleton; anything that
  takes over 8 s adds a line of text saying what is being waited for.
- **Sketch notation:** `[Button]`, `[ A | B ]` switch, `(•) radio`, `[x] checkbox`, `▸` focus, `░` skeleton,
  `…` truncated text.

## Routes

| Route | Screen |
|---|---|
| `/setup` | [First-run setup](#first-run-setup) |
| `/` | [Home](#home) |
| `/browse?list=&day=` | [Browse](#browse) |
| `/search?q=` | [Search](#search) |
| `/show/:anilistId` | [Show page](#show-page) |
| `/show/local/:localId` | Show page for an unmatched result |
| `/watch` | [Player](#player) (in-window back end only) |
| `/watchlist` | [Watchlist](#watchlist) |
| `/downloads/queue`, `/downloads/library` | [Downloads](#downloads) |
| `/history` | [History](#history) |
| `/settings/:page` | [Settings](#settings) |

Back (mouse back button, `Alt+Left`, controller B) follows the navigation history. The
player route is never left in history: leaving it returns to the screen it was opened
from.

## App shell

```
  ( ☾  [Home]  Browse  Watchlist  Downloads  History )   ( 🔍 Search anime…   ↓ 2   ⚠   ⚙ )   top bar
  ( ⚠ The source may have changed. [Check for engine update]                         [×] )   banner slot

                               screen content, which scrolls under the bars

┌─────────────────────────────────────────────────────────────────────────────────────────┐
│  ▶ Frieren   Episode 7    ────●──────────    ⏮ ⏯ ⏭   12:04 / 23:40    ⤢                 │  now-playing bar
└─────────────────────────────────────────────────────────────────────────────────────────┘
```

| Part | Content | Behaviour |
|---|---|---|
| Top bar, left | The mark; Home, Browse, Watchlist, Downloads, History | The mark is decoration and leads nowhere. The current page has the accent tint; `/search` counts as Browse. |
| Top bar, right | Search field; sync indicator (only when a tracker is connected); downloads indicator (only while a job is unfinished) with the number that wait or run, and another icon when they are paused or need attention; the "Untested engine" mark while an untested script is active ([Engine page](#engine-page)); Settings, as an icon; nothing else | Search field: Enter goes to `/search?q=`; focus shows recent searches. Sync indicator opens the sync status popover. Downloads indicator opens `/downloads/queue`. |
| Banner slot | At most one banner, by priority: data that cannot be used, such as that of a newer version → a warning of the project ([12](12-updates.md#the-manifest)) → engine health → other notices of the project → app update available → tracker needs sign-in → offline | Each has one primary action, at most one secondary text link and, unless it blocks use, a dismiss button. Dismissed banners return when the condition next changes. The one of an app update is not shown on About, which says the same. |
| Now-playing bar | Shown while a session exists on an **external** back end | See [External playback](#external-playback). |
| Mini player | Shown instead of the now-playing bar for the **in-window** back end when the user leaves `/watch` while playing | 320×180 tile, bottom right, above content. Play/pause, close, expand. |
| Toasts | Bottom centre, above the now-playing bar; at most three stacked | 5 s; 10 s when the toast carries an action; errors stay until dismissed. Each may carry one action. |

The two bars and the banner float over the top of the content, which begins below them and
scrolls under them ([S24](appendix-b-open-spikes.md#s24-a-floating-bar-and-artwork)). Where the
window, the text size or the language leaves too little room, the bars give way in the order that
[`DESIGN.md`](../DESIGN.md#components) names; no page and no mark ever loses its name.

The shell hides entirely on `/setup` and on `/watch` (fullscreen or not).

## First-run setup

Shown when `setup.completed` is false: every address of the app leads to `/setup`, and once
it is finished `/setup` leads to Home. Where the stored data cannot be read, or cannot be
changed, there is no setup, because nothing could record it. Four steps, one screen each, with
no top bar or banners. A step is no address of its own. Back, which is also `Escape`,
`Alt+Left` and the mouse's back button, goes to the step before; no other shortcut leads out
of the setup ([14](14-i18n-and-accessibility.md#keyboard-shortcuts)). Nothing is downloaded
without a click, and the source is not asked before the notice was accepted and a button was
pressed. Before the notice is accepted Moonreel itself contacts nobody: the check of the
signed list and the questions to AniList about shows that are not described wait for it. A
queue of downloads left from an earlier run waits until the setup is finished. Someone who
used the app before there was a setup is treated the same.

**1. Welcome**

```
            ☾ Moonreel

   Moonreel hosts no video. It finds streams with ani-cli, an open-source
   script, from a third-party site.

   Language   [ English            ▾ ]

   [x] I understand that the streams come from a third-party site that
       Moonreel does not control.
       What does this mean?
                                              [ Continue ]
```

Continue is disabled until the box is ticked, and records the acceptance
(`setup_accept_notice`). "What does this mean?" opens the text in
[13](13-legal-and-distribution.md#in-app-notices).

**2. Tools.** Runs `setup_status()` and lists what Moonreel needs on this OS in one card, with a
row for each kind of tool. A row that is ready says what it found; only a row that is not ready
is marked, and in it each tool that is there still says that it was found.

```
   What Moonreel needs

   ┌──────────────────────────────────────────────────────────────────┐
   │ Shell                                                            │
   │   sh, sed, grep, curl found                                      │
   ├──────────────────────────────────────────────────────────────────┤
   │ Video player                                                     │
   │   mpv found                                                      │
   ├──────────────────────────────────────────────────────────────────┤
   │ Download tools                                          Missing  │
   │   yt-dlp 2026.12.12 found                    [ Choose a file… ]  │
   │   ffmpeg   Not found     [ Install (55 MB) ] [ Choose a file… ]  │
   ├──────────────────────────────────────────────────────────────────┤
   │ Site protection help                                    Optional │
   │   curl-impersonate   Not found          [ Install (11 MB) ]      │
   └──────────────────────────────────────────────────────────────────┘

   Next, Moonreel checks that it works: it asks the source for one show.

   [ Back ]          [ Check again ]  [ Install missing (96 MB) ]  [ Continue ]
```

- The rows and what each offers are those of the Tools page ([Settings](#settings)): a managed
  download ([11](11-platforms-and-packaging.md#tools)) or "Choose a file…" (OS file dialog,
  `setup_choose_path`).
- Packages that the system should provide are shown as a command with a [Copy] button, for the
  detected distribution instead of an Install button.
- What is said about downloads, about installing by hand and about the check that follows is
  there only where it is true: something can be downloaded, something is missing, Continue starts
  a check.
- Progress per tool from `moonreel://setup/progress`: "Downloading 34 MB of 96 MB",
  "Unpacking", "Testing". The checksum is taken while the bytes arrive, so checking it is no
  step of its own.
- A build without manifest keys offers no Install button: it says that it cannot install tools,
  and shows the package command and "Choose a file…".
- Continue is allowed when the shell runtime is present and an ordinary play would find a
  player. Syncplay alone is none, since it plays through mpv or VLC; a custom command that is
  set as the player counts, and is named. Missing download tools only disable downloads (with a
  notice on the Downloads screen): without ffmpeg the step says that downloading is off, while
  yt-dlp is only the better way ([06](06-downloads.md)).
- The package command is for what is missing: it changes nothing where a copy is there. Without
  a player, the page gives the Flatpak command for mpv where the system's mpv is too old, where the
  Flatpak is asked for and not there, and on a system whose root is read-only. Where it is asked
  for, the player row also has the switch "Use the Flatpak of mpv".

**3. Check.** Runs the engine self-test ([04](04-engine-ani-cli.md#health)), which the step
says it does and which starts on arrival: the button before it was pressed below the sentence
that announces it. Its three steps show their result when the test has ended. It can be left
with "Skip the check" while it runs. On failure: the mapped error of the step that failed,
"Check again" and "Continue anyway", and a way back to step 2 where a tool is the matter. A
test that passed is not run again on coming back to the step.

**4. Your library.** Only where an import of ani-cli's history would add something: "Import
14 shows from your ani-cli history? The file is …", with what would be skipped, [Skip]
[Import 14 shows]. A history that cannot be read is said here, with Retry. Connecting a
tracker is offered here once trackers exist.

The last step's button is Finish: it records that the setup is done (`setup_finish`) and
leads to Home.

## Home

```
  ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░▒▒▒▒▒▒▒▒▒▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓
  Frieren                                                         the show's wide
  An elf looks back on the journey she made with her              picture, behind
  companions.                                                     the bars as well
  [▶ Continue episode 7]  (⋮)  12 min left
  ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░▒▒▒▒▒▒▒▒▒▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓

  Continue watching
  ┌────┬───────────────────┐ ┌────┬───────────────────┐
  │    │ Dandadan          │ │    │ Orb               │   ›
  │    │ Episode 3,        │ │    │ Episode 15, new   │
  │    │ 9 min left  ▓▓▓░░ │ │    │                   │
  └────┴───────────────────┘ └────┴───────────────────┘

  Airing this season      [All] Mon Tue Wed Thu Fri Sat Sun
  ┌────────┐ ┌────────┐ ┌────────┐ ┌────────┐ ┌────────┐ ┌────────┐   ›
  …

  Trending now
  …

  From your watchlist
  …
```

| Rail | Source | Card shows | Primary action |
|---|---|---|---|
| Continue watching (F-HOME-1) | Local progress ([07](07-data-and-storage.md#rules-the-schema-cannot-express)) | A wide card: the poster at its side, title, progress bar, "Episode N, M min left" or "Episode N" or "Episode N, new"; for a show that waits for its next episode, "Episode N in 2 days", or "No date yet" when AniList names no date for it | Play that episode, resuming; a show that waits, and an episode the source was not seen to have, open the show page |
| Airing this season (F-HOME-2) | AniList | Poster, title, "Ep N in 2 d" or "Ep N aired" | Open show page |
| Trending now (F-HOME-3) | AniList | Poster, title, score | Open show page |
| From your watchlist (F-HOME-4) | Local entries with status Planning of which nothing was watched | Poster, title | Open show page |

- **The featured show** stands above the rails. It is the first card of Continue watching that
  names an episode, and that card is left out of the rail. Its button is "Continue episode N",
  which plays, resuming, where the source was seen to have the episode, and "Open show" where it
  was not. Where no show can be gone on with, it is the first show of this season that is not in
  Continue watching, with "Open show"; that one stays in its rail. With neither, and where what is
  on this computer cannot be read, there is no featured show.
- It shows the title, at most two lines of AniList's description, in whole sentences where they
  fit, what is left of the episode, and a menu button with the menu of its card. The description
  and the wide picture are not in AniList's lists: they come from the show's stored details, at once
  where there are any, and are asked of AniList once where those are missing or out of date
  ([08](08-metadata-and-trackers.md#freshness)). Nothing waits for them, and the button is the
  same one before and after, in the same place. A show without a wide picture has its poster after
  the text, where the window has room for it.
- A rail with no items is not shown. If all rails are empty (fresh install, offline):
  an empty state, "Search for a show to start", with a button that puts the focus in the
  search field.
- Each rail scrolls horizontally. The titles of the two rails from AniList link to the
  whole list on [Browse](#browse).
- "Episode N, new", and "New episode" at the featured show: the episode aired after the last watched one was finished. It is judged
  from AniList's stored airing time of the next episode, taking one episode a week, so a
  show that has finished airing never says it. The source is not asked.
- When an airing that a card waits for is reached while Home is open, Home reads what is on
  this computer again, and the card names the episode and moves up.
- Poster card secondary menu (right click, long press, `Shift+F10` or the Menu key,
  controller X): every card has Open show and the watchlist statuses. A card of Continue
  watching, and the featured show where it comes from there, adds Remove from Continue watching and, if it names an episode, Mark episode N as
  watched; if the source was seen to have that episode, also Play episode N and, with
  downloads, Download….
- Day filter on the season rail filters by the weekday of the next airing time in the
  user's time zone.
- AniList unreachable: one line "Could not load listings" with Retry. A rail shows what
  is cached of it and is left out when there is nothing cached. Continue watching still
  works.

## Browse

```
  Browse
  Airing this season   Trending now
  ──────────────────
  [All] Mon Tue Wed Thu Fri Sat Sun
  ┌────────┐   ┌────────┐   ┌────────┐   ┌────────┐   ┌────────┐
  …
  These lists hold only the most popular shows. Use the search for any other.
```

- The two lists of Home as whole grids, one at a time: the season at `/browse`, and what is trending
  at `/browse?list=trending`. Tabs at the top change between them.
- The season has the day filter of Home, for itself: `/browse?day=5` is what airs on Friday, numbered
  from Sunday as 0. A day on which nothing airs says so. An unknown day shows the whole season.
- What is chosen is in the address, so Back from a show finds the list as it was left. The whole
  season has no choice in its address, so that no screen has two and Back always changes something.
- Both show what is cached: the 50 most popular shows of the season, 20 that are trending. The line
  below the grid says that this is not everything there is.
- Cards, menus and states are those of the [rails of Home](#home). A list without a show has the
  empty state of Home in its place.
- A choice of season and year, should there be one, belongs beside the days.

## Search

```
  Results for "frieren"                                          [ ] Exact match

  ┌────────┐ ┌────────┐ ┌────────┐
  │ poster │ │ poster │ │ poster │
  └────────┘ └────────┘ └────────┘
  Frieren: Beyond     Frieren: Beyond     Frieren Mini…
  Journey's End       Journey's End S2
  TV  2023  28 ep     TV  2026  12 ep     ONA  2023
```

- The query runs through the engine (`engine_search`), not AniList: results are what can
  actually be played.
- **Exact match** (F-SRCH-3, default from `search.exact`) keeps only titles equal to the
  query, by ani-cli's own rule ([04](04-engine-ani-cli.md#exact-match)). It filters the
  results already fetched; it does not search again.
- A **Sub / Dub** toggle appears beside it only when the active engine pack's source
  lists different shows per version (`mode_scope` is `all`). With ani-cli 5.2.4 results
  are the same for both, so the toggle is absent and the choice is made on the show page.
- What is switched on the screen is part of its address, so Back from a show finds the
  list as it was left. A new search starts from the settings again.
- States: skeleton grid while searching (with "Asking the source…" after 8 s); results;
  "No results for …" with one sentence of suggestions (check the spelling, try the Japanese
  title, and, with it on, turn off Exact match); engine error with the mapped message and Retry.
- A result without an AniList match shows a placeholder poster and the source's title; a
  tentative match shows a small "Check match" mark ([Wrong show?](#wrong-show)).
- Limited mode (engine in fallback mode) shows the one-line notice from
  [04](04-engine-ani-cli.md#which-pack-and-mode-is-used) above the grid.
- With an empty query the screen shows recent searches (F-SRCH-2), each removable, and
  "Clear all".
- A newer search cancels the one in flight.

## Show page

```
┌───────────────────────────────────────────────────────────────────────────────┐
│ wide picture, behind the bars as well, under a wash where the words stand     │
│  ┌────────┐  Frieren: Beyond Journey's End                                    │
│  │ poster │  葬送のフリーレン                                                   │
│  │        │  TV   2023   Finished   28 episodes   24 min   ★ 9.1              │
│  └────────┘  Adventure   Drama   Fantasy                                      │
│  [ ▶ Continue Ep 7 ] (▾)  [ + Watching ▾ ]  [ ↓ Download ]  (⋯)                │
├───────────────────────────────────────────────────────────────────────────────┤
│ Synopsis (3 lines)                                              [ Show more ] │
├───────────────────────────────────────────────────────────────────────────────┤
│ Episodes   [ Sub | Dub ]          [ Select ]                26 available      │
│  ✓  1                                                              ↓          │
│  ✓  2                                                                         │
│  …                                                                            │
│  ◐  7    12:04 of 23:40                                            ↓          │
│     8                                                                         │
├───────────────────────────────────────────────────────────────────────────────┤
│ Related    Season 2 (Sequel)   ●●● Mini Anime (Side story)                    │
└───────────────────────────────────────────────────────────────────────────────┘
```

**Header**

- The words beside the poster stand on its lower edge and the buttons below both, so that a button
  keeps its place when the facts and the wide picture arrive, as long as the words are no taller than
  the poster. A title is never cut here, so under a very long one the buttons move down when the
  facts arrive. Without a wide picture the same column stands on the canvas.
- Primary button: "Play Ep 1" (nothing watched), "Continue Ep N" (in progress or next
  unwatched), "Watch again" (all watched). Its menu arrow offers "Play from the beginning",
  "Play a range…" (F-PLAY-13) and, under "Play with…", each available back end, for that play
  only. "Play with…" is left out where the only one available is the one a play would use
  anyway.
- "Play a range…" asks for the first and the last episode (from the next one to the end until
  others are written) and plays the episodes of the list between them. Where the player that a
  play would use now cannot be controlled, the item is greyed but can still be reached, and a
  line under it says why: "Not available in VLC. Switch to mpv.", or "Range play needs mpv."
  where no controllable player is found ([05](05-player.md#range-play)).
- Watchlist button: "+ Add to watchlist" or the current status; menu with the five
  statuses, "Score and dates…", "Remove from watchlist".
- Download opens the [download dialog](#download-dialog) with "all unwatched" preselected.
- `⋯` menu: Wrong show?, Open on AniList, Refresh, Copy title.
- Facts line: format, year, status, episode count, length, AniList score. For a show
  still airing: "Episode 12 airs in 2 days" (F-SHOW-1).

**Episode list** (F-SHOW-2)

- Numbers come from the engine for the selected mode; there are no episode titles or
  thumbnails (ani-cli provides none, and Moonreel does not add another source for them).
- Row marks: ✓ watched, ◐ in progress with position, ↓ downloaded (with "Possibly
  incomplete" where the file was kept although too short), a spinner while that episode is
  downloading, a clock while it waits in the queue. They are of the version the switch shows.
  "Possibly incomplete" stays for as long as that file is in the library; while it is
  downloaded again, the spinner or the clock stands beside it.
- Where the list cannot be loaded and episodes of the show are downloaded, those are listed,
  with "The list from the source could not be loaded. These are the downloaded episodes."
  and [Retry].
- Click, Enter or A plays the episode. A row shows that it can be clicked only under the
  pointer or with focus; whether it needs a cue at rest is not settled. Row menu: Play, Play from the beginning,
  Download, Mark watched / unwatched, Mark all up to here as watched, and "Play with…" as above.
- Lists over 100 episodes show range tabs (1–100, 101–200, …) and a "Jump to episode"
  field. The list is virtualised.
- "Select" turns on checkboxes for batch download or batch mark.
- The sub/dub switch (default from `playback.mode`, remembered per show for the session)
  sets the version for Play and Download. With ani-cli 5.2.4 the episode list is the same
  for both, so the list does not reload, and a missing dub is discovered when an episode
  is first resolved: the error offers [Play sub], and the switch then reads "Dub (not
  found)" for that show until the list is refreshed. When the pack's `mode_scope` is
  `all`, the switch reloads the list, and an empty dub list says "No dub available from
  the current source."
- Where the source cannot give an episode and the other version of it is downloaded, the error
  offers [Play downloaded sub] or [Play downloaded dub]. Nothing switches on its own, neither for
  Next nor for auto-next or a range.
- Refresh in the `⋯` menu asks the source for the list again (it is otherwise cached for 30
  minutes), and AniList for the show. While the source is asked, "Asking the source…" stands at the
  end of the line above the list.
- In the same place stands how many episodes the source has ("26 available"), where that is not the
  number of episodes in the header.

**States**

| State | What shows |
|---|---|
| Metadata loading | Skeleton header; episode list loads independently |
| Episode list loading | Skeleton rows; "Asking the source…" after 8 s |
| Not available from the source | Header and synopsis as usual; the list area says "Not available from the current source" with [Search the source manually] |
| Engine error | Mapped message with Retry in the list area; header stays usable |
| AniList unreachable, show cached | Everything from cache with "Last updated 3 days ago" |
| Unmatched show | Source title, placeholder poster, episode list, [Match to AniList]. Play works; Download and the watchlist button identify the show first ([08](08-metadata-and-trackers.md#shows-that-are-not-identified-yet)) |
| Not yet aired | "Starts on 5 January" in the place of the list, or "Starts in January 2027" where AniList knows the month or the year only. The source is still asked: what AniList said may be days old, so a list that is there is shown |

## Player

The in-window player (`/watch`). External back ends have no screen of their own; see
[External playback](#external-playback).

```
┌───────────────────────────────────────────────────────────────────────────────┐
│ ←  Frieren: Beyond Journey's End   Episode 7                    Play with… ▾  │
│                                                                               │
│                                                                               │
│                              (video)                                          │
│                                                                               │
│                                                          ┌──────────────────┐ │
│                                                          │  Skip intro  ⏭   │ │
│                                                          └──────────────────┘ │
│  ──────────■■■■■■■■■■■■■■■■■■■●────────────░░░░░░──────────────────────────   │
│  ⏮  ⏯  ⏭   12:04 / 23:40        🔊 ───●──   CC   1080p   1×   ☰   ▣   ⛶       │
└───────────────────────────────────────────────────────────────────────────────┘
```

| Control | Behaviour |
|---|---|
| ← | Leave the player. While playing, the video continues in the mini player. |
| Play with… | Hand this episode to another back end at the current position. |
| Seek bar | Played part, buffered part, segment marks (intro, outro, recap) in a second colour. Hover shows the time. Click or drag seeks. |
| ⏮ ⏭ | Previous and next episode in the list; disabled when there is none. |
| Volume | Slider and mute. Scroll wheel over the video changes volume. |
| CC | Subtitles on/off; menu with size and delay (±0.1 s steps). Greyed with "No subtitles for this stream" when none exist. |
| Quality | The qualities in the session's link list; "1080p not available, playing 720p" appears as a toast when the preference could not be met. |
| Speed | 0.5×, 0.75×, 1×, 1.25×, 1.5×, 2×. |
| ☰ | Episode drawer: the show's episode list, sliding in from the right; choosing one plays it. |
| ▣ | Mini player. |
| ⛶ | Fullscreen. Double click on the video also toggles it. |
| Skip button | Appears while inside a skippable segment ([05](05-player.md#skip-segments-aniskip)). |

Overlays, one at a time:

- **Loading:** poster, title, and the step in words: "Finding the episode…", "Loading
  the stream…". Cancel returns to the previous screen.
- **Buffering:** a small spinner in the centre after 500 ms.
- **Next episode card** (bottom right, at end of file, or when the outro is skipped to
  the end; [05](05-player.md#resume-watched-and-next-the-rules)):
  "Next: Episode 8 in 7" [Play now] [Cancel]. After the last available episode:
  "Episode 13 airs on Friday" or "You are up to date".
- **Error:** the mapped message, [Retry], [Play with…], [Back]. The position is kept.

Controls hide after 3 s without input while playing; the cursor hides with them.
Keyboard and controller mappings: [14](14-i18n-and-accessibility.md#keyboard-shortcuts).

### Resume prompt

The same for every back end, and shown **before** a session starts, on the screen where
Play was pressed:

```
  Frieren, episode 7
  Resume from 12:04?            [ Start over ]   [ Resume ]      (Resume in 10…)
```

| `playback.resume` | Behaviour |
|---|---|
| `ask` | The dialog appears when the episode has a saved position that qualifies ([05](05-player.md#resume-watched-and-next-the-rules)). Resume is chosen automatically after 10 s. Escape cancels the play |
| `always` | Resumes without asking |
| `never` | Starts from the beginning |

The dialog is skipped when the action already says which is wanted: a Continue watching
card and "Continue Ep N" resume; "Play from the beginning" starts over; auto-next and
range play start at the beginning. The page then calls `player_play` with
`start = Resume` or `Beginning`; Rust never asks. A change of episode within a session follows
[05](05-player.md#resume-watched-and-next-the-rules).

### External playback

When an episode plays in an external player there is no player screen. The now-playing
bar at the bottom of the shell is the whole interface, and it has four states:

```
 starting  │ ◌ Frieren   Episode 7     Finding the episode…                    [ Cancel ]
 playing   │ ▶ Frieren   Episode 7   ────●──────────   ⏮ ⏯ ⏭  12:04 / 23:40   ⋯   ⤢   ■
 launched  │ ▶ Frieren   Episode 7     Playing in VLC                          [ Stop ]
 error     │ ! Frieren   Episode 7     The stream could not be loaded.  [ Retry ] [ Play with… ] [×]
```

| State | When | Controls |
|---|---|---|
| Starting | Session is Resolving or Loading | The step in words ("Finding the episode…", "Loading the stream…", "Starting mpv…") and Cancel |
| Playing (mpv) | Session has the `control` capability | Title (opens the show page), previous, play/pause, next, seek bar with segment marks, time, `⋯` More, `⤢` Bring player to front (not built yet: no command raises the player's window), `■` Stop |
| Launched (VLC, Syncplay, custom) | Launch-only back end | Title, "Playing in <player>", Stop, which closes the player |
| Error | The session failed | The mapped message and its actions; dismiss returns the bar to hidden. This is the one surface for playback errors of external sessions |

**More (`⋯`)** opens a popover above the bar with what the bar has no room for: volume
and mute, subtitles on/off, quality (the session's list), speed, "Skip intro" while a
segment is offered, and "Episodes" (opens the show page scrolled to the list).

Offers that the in-window player shows as overlays appear, for external sessions, both in
the player's own window as text ([05](05-player.md#skipping-and-next-inside-mpvs-own-window))
and in the bar: a skip segment adds [Skip intro] to the bar's right side and is marked on the seek bar. The
place of the button is held while the file has segments, so that nothing moves when it comes
or goes. The auto-next countdown turns the bar into "Next: Episode 8 in 7" [Play now] [Cancel]; the second click of a double click and a held key do not press Play now. After a
launch-only player exits without a clear result, the bar asks "Mark Episode 7 as
watched?" [Yes] [No] for 30 s; the focus goes to the question, not to a button.

During a range the line under the title reads "Episode 4" and, apart from it, "Range 3–8". Where a stream or a
player failed, "Play with…" offers the other available players.

## Watchlist

```
  Watchlist
  [ Watching 12 | Planning 31 | Completed 140 | Paused 3 | Dropped 5 ]

  [ Sort: Last watched ▾ ]    [ Grid | List ]                  [ Filter by title ]

  ┌────────┐ ┌────────┐ ┌────────┐
  │ poster │ │ poster │ │ poster │
  │▓▓▓▓▓░░░│ │▓▓░░░░░░│ │▓▓▓▓▓▓▓▓│
  └────────┘ └────────┘ └────────┘
  Frieren        Dandadan       Orb
  7 / 28         3 / 12         15 / 25  New episode
```

- Tabs are the five statuses with counts (F-LIB-1). LB/RB or `Ctrl+Tab` and
  `Ctrl+Shift+Tab` switch tabs.
- Sort: last watched (default), title, score, progress, date added. Title runs from A; the
  others put the newest or highest first and what has no value last. Progress is the share
  of the episodes watched, and shows of unknown length follow by their count. List view
  adds columns for score, progress, started and finished dates.
- The filter keeps the shows of the open tab whose title, in any of its languages,
  contains what was typed, without regard to case or accents. A filter that matches
  nothing says so and offers "Clear filter".
- Under a card: episodes watched of the total (`?` while unknown), and "New episode" when
  one came out since the last one was finished. A card opens the show page. The switch between
  grid and list is named "View" for a screen reader only.
- Card menu: Play next episode, Open show, Change status, Score and dates…, Remove. "Play
  next episode" is offered only when the source was already seen to have it
  ([07](07-data-and-storage.md#rules-the-schema-cannot-express)).
- **Score and dates dialog** (F-LIB-2): score slider 0–10 in half steps with "No score",
  started and finished date pickers, rewatch count, private notes (stored locally only).
  It is also on the show page, in the watchlist button's menu. Save writes only what was
  changed. The dialog stays until that is stored. When it could not be, the dialog stays with
  everything typed and says why above its buttons, until Save is pressed again; a toast says
  it only if the dialog was left meanwhile.
- Removing asks first. "Also forget watched episodes and resume positions" is offered,
  unticked; history is not changed either way.
- Empty tab: "Nothing here yet" and a link to Search.
- A sync problem for an entry shows a small warning mark; hovering names the tracker and
  reason.

## Downloads

Two tabs.

**Queue** (`/downloads/queue`)

```
  Downloads   [Queue 5] [Library]                 [ Pause all ]  [ Clear finished ]

  ≡ Frieren   Episode 8       1080p  sub      ▓▓▓▓▓▓░░░░  61 %   4.2 MB/s   2 min   ⏸ ✕
  ≡ Frieren   Episode 9       1080p  sub      Finding the episode…                 ⏸ ✕
  ≡ Frieren   Episode 10      Best  sub       Waiting                              ⏸ ✕
  ≡ Dandadan  Episode 4       720p  dub       Paused                               ▶ ✕
  ! Orb       Episode 16      Best  sub       No dub available     [ Retry ] [ Use sub ] ✕
```

- Row states follow [06](06-downloads.md#states): Waiting, Finding the episode,
  Downloading (percent, which counts the fragments where the size is unknown, speed, time
  left; how much has arrived where there is no percent), Finishing, Paused, Failed (message
  and actions), Done.
- `≡` drags to reorder; row menu has Move to top, Move up and Move down, so that nothing needs a
  drag. Keyboard: `Alt+Up`/`Alt+Down`. The drag uses pointer events, not the web view's drag and
  drop, which the host takes for files dropped on the window.
- Queue-wide: Pause all / Resume all, and Clear finished while something has finished. A queue paused for disk space shows
  a banner row with the free space, [Open settings] and [Resume].
- Cancel asks first only when something has been downloaded that would be lost. [Replace]
  always asks, and says that the file is overwritten for good where there is no trash.
- Missing download tools: the tab shows the explanation and [Install download tools], which leads
  to the download tools of the Tools page.
- Empty: "No downloads. Use the Download button on a show page."

**Library** (`/downloads/library`, F-DL-7)

```
  Frieren: Beyond Journey's End                      8 episodes   4.6 GB    [ ⋯ ]
     1  1080p  sub  subtitles embedded     580 MB                    ▶  📁  🗑
     2  …
  Dandadan                                           3 episodes   1.1 GB    [ ⋯ ]
```

- Grouped by show, the one with the newest file first, collapsed by default beyond the first
  three shows.
- A file that was kept although it is too short is marked "Possibly incomplete", with its
  length and [Download again].
- Per file: play (offline), reveal in file manager, delete (with confirmation). Per show:
  Play next unwatched, Delete all, Open show.
- Missing files are greyed with "File not found" and [Remove from list].
- Footer: total size, the download folder path with [Change…], [Rescan] and, while a file is
  missing, [Clean up missing].

### Download dialog

```
  Download Frieren: Beyond Journey's End

  Episodes   ( ) Episode 8
             ( ) Selected (3)
             ( ) Range  [ 8 ] to [ 28 ]
             ( ) All (28)
             (•) All unwatched (21)

  Version    [ Sub | Dub ]
  Quality    [ Best ▾ ]
  Subtitles  [ Inside the video file ▾ ]

  21 episodes, about 12 GB. 148 GB free in /home/…/Videos/Moonreel.

                                                  [ Cancel ]  [ Download 21 ]
```

- Options and defaults: [06](06-downloads.md#enqueueing-from-the-ui).
- The summary line updates live. Already-downloaded and already-queued episodes are
  subtracted and named: "3 already downloaded".
- Over 50 episodes: the button becomes "Download 120…" and asks once more.
- Not enough space: the summary turns into a warning and the button is disabled.
- A possibly incomplete episode counts as downloaded and is named; [Download again] in the
  Library replaces it. Once it has a job, it counts as queued or failed, as the job does, and
  is still named. A failed job is left to Retry. A file marked as missing is looked for
  again before anything is counted.

## History

```
  History                                         [ Clear… ]

  Today
    21:40   Frieren   Episode 7                              24 min   ▶
    20:10   Dandadan  Episode 3                              12 min   ▶
  Yesterday
    …
```

- Grouped by day in the computer's time zone, newest first, infinite scroll (F-LIB-3).
  One row per sitting (`history_events`): time, show and episode, and how long it ran. The
  player is not named.
- Row action: play again (resumes, in the version of that sitting; one stored before the
  version was kept uses that of the episode's resume position, else the preferred one); row
  menu: Open show, Remove from history. Removing a row keeps what was watched of the episode.
- A further page that could not be read says so under the list, with Retry. Once it is read,
  the focus that was on Retry goes to the first row of it.
- "Clear…" opens a dialog with the scopes from
  [07](07-data-and-storage.md#rules-the-schema-cannot-express): history list only, chosen
  to begin with; watched marks and resume positions too; recent searches; everything. Each
  option says what is kept.

## Settings

Left column of pages in four groups (App: General, Notifications. Watching: Playback,
Players. Library: Library, Downloads. System: Engine, Tools, Privacy, Advanced, About),
content on the right: one card for each group of settings, its rows apart by a hairline.
What takes something away stands last on Advanced. Every setting, its default and range:
[09-settings.md](09-settings.md). Changes apply at once; there is no Save button. A
setting that needs a restart says so beside it, and where that holds for a whole group, once
for the group.

| Page | Contents |
|---|---|
| General | Language, theme, title language, text size, reduced motion, controller mode, start screen, exact match, remember searches |
| Playback | Default player, sub or dub, quality, resume, watched threshold, auto-next, skipping, subtitles |
| Players | Detected players with paths and versions, extra mpv flags, custom command editor, in-window player options |
| Downloads | Folder, folder for unfinished files, naming template with live example, quality, subtitles, parallel jobs, connections per job, speed limit, free-space floor, retries, close behaviour, keeping the computer awake |
| Library | Auto-add, ani-cli history import and write-back, export, import |
| Trackers | One card per tracker: connect or account, last sync, pending count, Sync now, Sign out; open conflicts |
| Notifications | Download finished, new episodes |
| Engine | [Engine page](#engine-page) |
| Tools | The rows of setup step 2, every tool listed with its version, where it is from and its path; Install, Update and Remove for Moonreel's own copies (no Update for one that is not used, as where the system has its own); "Choose a file…" and "Forget the chosen file"; "Check again"; the switch of "Site protection help" ([09](09-settings.md#advanced)) |
| Privacy | The list of hosts Moonreel contacts and why; clear history |
| Advanced | Proxy, image cache size, log level, log viewer, open logs folder, export diagnostics, clear image cache, clear metadata cache, reset settings, delete all data |
| About | Version and install kind ([11](11-platforms-and-packaging.md#install-kinds)), "What's new" in a dialog ([12](12-updates.md#changelog)), "Updates": what the last check found and what can be done about it, or that a new version is installed and waits for a restart, "Check now", auto-check and channel ([09](09-settings.md#updates), [12](12-updates.md#the-app)); in a build that looks for no new version only that, with the page of the releases, the licences of Moonreel and of what it carries, the source (the tag of this version in a published build, else the repository), the notices from [13](13-legal-and-distribution.md), where to report a problem and under which rules. Opening it contacts nobody |

A page, and a setting on it, is listed once it has something to show or to change; an
address that names no page shows the first one. A setting that takes effect later says when:
beside it, or once above its group. "Reset this page" is on the pages with settings. The Library page's actions:

- **Import history…** opens a dialog with the preview of
  [07](07-data-and-storage.md#ani-cli-history-g7): where the file is, what will be added,
  and each line that cannot be taken with the reason (the first 50, then a count).
  Nothing is written before its button, which names the number of shows. With no file, or
  nothing new, the dialog says so and only closes. The file is read at each opening, and the
  button is there only for what that reading found. If the file has changed by the time the
  button is pressed, the result says what was done.
- **Export…** and **Import…** open the system's file dialog. The result, or why it failed,
  is a toast; closing the dialog does nothing. The open dialog shows library files, or every
  file: a file saved under a name of the user's own need not end in `.json`.

### Engine page

```
  Engine

  Status
     ● Working
     Moonreel finds shows, episodes and streams with it.
     Last used 2 minutes ago
     ani-cli   5.2.4
     Package   5.2.4-miruro-1
     Mode      Full
     Uses      /bin/sh  /usr/bin/curl
     Site protection help   Not installed   Open Tools
     [ Test now ]

  Updates
     Install engine updates automatically                              [x]
     Last checked 3 hours ago
     Up to date
     [ Check now ]

  Newest ani-cli
     Gets the newest version straight from its authors, before anyone has
     checked it for Moonreel. It is tested first.
     [ Try newest ani-cli (untested) ]

  Versions
     5.2.4-miruro-1    In use     Checked for Moonreel     Test passed
     5.2.3-hianime-2                Checked for Moonreel       [ Use ]  [ Remove ]
```

- Status, the first that is true: Not working (no engine, with [Repair]), Untested engine in
  use, Not working (the health banner is due, [04](04-engine-ani-cli.md#health)), Limited (fallback
  mode, with the reason), Not used yet, Working. Under it is how the last use of the source ended.
- "Test now" runs the self-test and expands a three-row result with durations.
- Updates offers the newest checked version only, with one button that fits: Install, Test and
  use, or Test again. A test that got no answer is called unclear and not failed. An older
  version is under Versions and has [Use], not Install.
- "Use" pins a pack (`engine.pinned_pack`) and shows that automatic updates will not switch away
  from it, with [Unpin]. "Reset this page" leaves the pin.
- A build without manifest keys ([G63](17-decisions.md)) says that it gets no checked updates, and
  has neither the switch nor "Check now". A pin and [Unpin] are there as in any other build.
- The untested button is always there. It opens the dialog in
  [12](12-updates.md#the-escape-hatch), whose safe button has the focus at each step. A click outside does not close it, and the
  second click of a double one does nothing. The test goes on when the dialog is closed, and a toast tells how it ended. How the last try went stays on the
  page. While an untested pack is active, a persistent "Untested engine" chip sits in the top
  bar and links here.

The health banner has one button, for the first of these that is true:

| State | Button |
|---|---|
| An untested engine is in use | Use the checked engine |
| A newer checked version is known, and a version is pinned | Unpin and update: one press does both, also with automatic updates off |
| A newer checked version is known | Update engine |
| The newest one needs a newer Moonreel | Open engine page |
| The last check failed | Check again |
| No check within the last hour | Check for engine update |
| The newest ani-cli was tried and failed, less than a day ago and since the engine in use was taken into use | Open engine page |
| None of these | Try newest ani-cli (untested) |

One that was dismissed comes back when an update is found, also while a version is pinned, or when the engine has worked and
breaks again. The toast "Engine update available" comes only where Moonreel does not install by
itself, and not on this page.

## Tracker sign-in, first sync and conflicts

**Sign-in.** From Settings → Trackers or setup step 4.

- AniList and MyAnimeList: a dialog says "Your browser will open. Approve Moonreel there
  and come back." with a spinner, [Open browser again] and [Cancel]. On return the dialog
  shows the account name and avatar. If nothing returns in 2 minutes the fallback field
  from [08](08-metadata-and-trackers.md#sign-in-flow-in-the-app) appears.
- Kitsu: email and password form, with the line "Your password is sent to Kitsu once and
  is not stored."

**First sync dialog**

```
  Connect AniList                signed in as moonwatcher

     In Moonreel only            4 shows     → will be added to AniList
     On AniList only           212 shows     → will be added to Moonreel
     Same on both               31 shows
     Different                   6 shows     → higher progress wins      [ Review ]

  Nothing is deleted on either side.

                                   [ Not now ]   [ Merge ]
```

"Review" lists the differing shows with both versions.

**Conflict dialog** (from the banner, the sync popover or Settings → Trackers)

```
  Frieren: Beyond Journey's End          AniList

                     Moonreel              AniList
     Status          Watching              Completed
     Progress        20 / 28               28 / 28
     Score           9                     8.5
     Changed         today 21:40           yesterday 09:12

                [ Keep mine ]   [ Keep AniList's ]            1 of 3   ›
```

**Sync popover** (top-bar indicator): per tracker, state (Up to date, Syncing, 3 pending,
Needs sign-in, Paused), last sync time, last error in words, [Sync now].

## Wrong show?

Opened from the show page menu or a "Check match" mark.

```
  Is this the right show?

  The source calls it:   "Sousou no Frieren 2nd Season"
  Moonreel matched it to:  Frieren: Beyond Journey's End (TV, 2023)

  ( ) Pick a different AniList entry      [ search field ]  → result list with posters
  ( ) Pick a different source result      [ search field ]  → engine results as text

                                              [ Cancel ]   [ Save ]
```

Saving re-keys progress to the chosen entry and marks the match as manual
([08](08-metadata-and-trackers.md#matching-a-source-result-to-anilist)). When progress or a
list entry exists, a confirmation comes first, and says whether they move along or, not having
come with this match, stay with the present show. Back from it returns to the dialog with its
search and choice. Save is available only while the chosen result is listed and marked: a new
search unmarks it. Either field searches only on Enter or its button, and what is typed here
does not join the recent searches. The first choice is unavailable for a show that no address
leads to.

## Controller mode

Active when the last input came from a gamepad, or always when `ui.controller_mode` is
`on` (default `auto`; on a Steam Deck in Gaming Mode `auto` starts in controller mode).

- Base text size rises one step; poster cards, rows and buttons use the large sizes in
  `DESIGN.md`; the top bar gives way as it does elsewhere.
- The focused element has the thick focus ring and a slight scale.
- A hint bar replaces the bottom 40 px of the shell:
  `Ⓐ Select   Ⓑ Back   Ⓧ Options   Ⓨ Search   LB/RB Tabs`. Hints change per screen.
- Text fields open Moonreel's on-screen keyboard on Ⓐ
  ([14](14-i18n-and-accessibility.md#on-screen-keyboard)).
- Menus and dialogs trap focus; Ⓑ closes the topmost layer.
- Moving the mouse or pressing a key leaves controller mode at once (unless forced on).

Navigation rules and the full mapping: [14](14-i18n-and-accessibility.md#spatial-navigation).

## Shared states

| Situation | Behaviour everywhere |
|---|---|
| Offline | Banner "You are offline". Home keeps Continue watching, the watchlist rail and what is cached from AniList; downloaded episodes play; Search explains that it needs a connection. Checked by failure of real requests, not by an OS "online" flag. Each service (the source, AniList) is judged by its own last request: the banner shows when none that has been asked was reached, and a dismissal lasts until one is reached and all are lost again. One service being away shows its own message where it matters. Retry asks AniList once, never the source, and loads what is on screen again when it gets through, except search results and episode lists from the source, which have a Retry of their own. |
| Engine not working | Engine banner; search and streaming show the mapped error; downloaded episodes still play; library, history and settings work. |
| No player found | The playback that was asked for fails with its reason and [Open Tools], which leads to the player row. |
| A tool is the matter | The error of a missing shell or program, of a missing player, and of a blocked request where the protection helper is not there, offers the way to its row of the Tools page. |
| Data from a newer version | Blocking banner; the app is read-only ([07](07-data-and-storage.md#migrations)). |
| Long lists | Virtualised; scroll position is restored on Back. |
| Destructive actions | Always a confirmation naming the thing and what is kept. Delete uses the OS trash where it exists. |

## Window and OS behaviour

- **Single instance.** A second launch focuses the first window and passes its arguments
  (deep links).
- **Close with downloads to go**, that is while a job runs, or waits (for a retry too) in a
  queue that is not paused, follows `downloads.on_close`
  ([06](06-downloads.md#closing-the-window-with-downloads-running)). A controlled player is
  mpv under Moonreel's control.

  | `downloads.on_close` | No controlled player | With a controlled player |
  |---|---|---|
  | `ask` | A question: keep downloading, pause and quit, or cancel. "Do not ask again" stores the answer. It says where Moonreel goes on: in the tray, or in a minimised window where there is none | The same, with "Pause downloads": the player stays |
  | `continue` | The window hides and Moonreel goes on in the system tray. Where there is none, the window is minimised, and a toast says why | The window hides |
  | `pause` | Moonreel quits, and the jobs are queued for the next start | The window hides, and the downloads wait until it is there again |

  A second close while the question is on the screen counts as `pause`, so a page that
  cannot answer never keeps the window; an app that stays takes the question off the page.
  An open question follows the player: once its session is over, the words are those of the
  column without one.
  Without a window Moonreel stays only while a controlled player or downloads need it, and up
  to a minute longer for a click on the notification that says the downloads are over.
- **Close while an external player is running:**

  | Player | Closing the window | Quit (`Ctrl+Q`, tray Quit) |
  |---|---|---|
  | mpv under Moonreel's control | The window hides and Moonreel keeps running without a window, so position saving, skipping and auto-next keep working. It quits by itself when the session ends. Starting Moonreel again shows the window | Position is saved, the player is told to quit, Moonreel exits |
  | VLC, Syncplay, custom command | Moonreel exits; the player keeps running, because Moonreel has nothing more to do with it. The elapsed-time rule for "watched" is applied with the time so far | Same |
  | In-window player | Playback stops, position is saved, Moonreel exits | Same |
- **Window state** (size, position, maximised) is restored. A window restored off-screen
  is moved onto the primary display.
- **Deep links:** only `moonreel://auth/<tracker>` is handled.
- **Tray icon:** only with the window hidden, and only while downloads continue, wait paused
  from the tray, or are over and their notification is still waited for
  ([06](06-downloads.md#closing-the-window-with-downloads-running)).
- **OS notifications:** download batch finished or stopped
  ([06](06-downloads.md#batches)); new episode (if enabled). Clicking one shows the window on
  the related screen, as long as Moonreel runs. So do the tray icon and its "Open Moonreel",
  on Downloads. Wayland may mark a window that was minimised or covered instead of raising it.

## Flows

**A. First launch to first episode**

1. Setup: welcome → tools (install missing) → self-test → skip library step.
2. Home shows trending and seasonal rails.
3. Type a title, Enter → Search → click a result → Show page.
4. "Play Ep 1" → player: "Finding the episode…" → "Loading the stream…" → playing.
5. At 85 % the episode is marked watched; the show is added to Watching; the next-episode
   card counts down.

**B. Continue from Home.** Click a Continue watching card → the player opens at the saved
position, without a prompt (the card already says "continue").

**C. Download a season for a trip.** Show page → Download → "All unwatched", 720p →
Download 21 → the queue trickles through → later, offline: Downloads → Library → play.

**D. The source broke.** Plays fail on several shows → the engine banner appears →
"Check for engine update" → a signed pack is found, installed, self-tested → banner
clears with the toast "Engine updated". If no signed pack exists: the banner offers the
newest ani-cli with its warning. If the project says that the source is down for everyone, that
banner takes the place of this one.

**E. Connect AniList.** Settings → Trackers → Connect → browser → back in the app → first
sync dialog → Merge → the watchlist fills in, posters load in the background.

**F. Watch with friends.** Show page → Play menu → Play with… → Syncplay → Syncplay's own
window opens → afterwards Moonreel asks whether to mark the episode watched if it could
not tell.

**G. Sofa with a controller.** Launch from Steam → controller mode → D-pad to Continue
watching → Ⓐ → player; LT/RT seek, Ⓐ pause, Ⓑ back.
