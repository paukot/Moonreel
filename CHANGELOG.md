# Changelog

What changed for people who use Moonreel, newest first. The technical side is in the commits.
An entry headed by a date alone is not released yet: it gets its version with the release.

## 1.0.2 (2026-12-30)

A small fix for the player.

### Fixed

- A click on the seek bar of the player no longer leaves a border around it. The border still shows
  where the keyboard or a controller is.

## 1.0.1 (2026-12-30)

Moonreel uses much less memory the longer it is open, and the command that installs it updates it again.

### Improved

- Less memory. After browsing a large library for a while Moonreel takes a little over half of what it took
  before, and it gives back what a video needed.
- What's new is easier to read, and stands under Settings, Updates too.

### Fixed

- The install command stopped without a word before it had downloaded anything. It now installs the
  newest version again, also over an older one.
- Closing the window ends a video that plays inside it. It could go on unseen, and kept Moonreel running.

## 1.0.0 (2026-12-30)

The first stable release. It has a new Home, one catalogue to browse, pages with tabs for every show, and
keeps AniList and MyAnimeList in step with your whole list.

### New

- A new Home. At the top stands the show you are watching, and below it rows for what is next on your disk, new
  files, the top ten of this week, what airs today, shows like those you watched and more. Choose the rows
  and their order under Settings, General.
- Browse is one page for the whole catalogue of AniList, in place of Discover. Filter by genre, tag, season,
  format, score, length, what is on your disk, what is in your list and more.
- Search from anywhere with Ctrl+K, the slash key or Y on a controller: the shows on your disk and in your
  list, then shows, studios and people on AniList.
- The page of a show has tabs for episodes, similar shows, details, cast and staff, related shows and reviews.
  Studios, voice actors, staff and characters have pages of their own.
- Rest the pointer on a card, or press I, to see what a show is about and play it from there.
- The Watchlist is now My List, with a table, changes to several shows at once, rewatches, notes and
  collections of your own. One editor holds everything that is kept of a show.
- My Library has more filters, a table, and a view of what takes up space on your disk. Folders without a
  match are shown as cards with a frame of an episode, and take fewer steps to match by hand.
- A queue with Play next and Add to queue, Shuffle for all episodes of a show, and a sleep timer.
- The player remembers the audio track, subtitles, subtitle delay and speed of each show. When an episode ends
  it shows the next one, then the next season or similar shows.
- With an AniList account: a profile page with your statistics and favourites, what the people you follow are
  watching, votes on recommendations, and AniList's notifications. With one of MyAnimeList: its
  statistics, suggestions and scores.
- Statistics from your own history, counted on this computer: time, episodes, days in a row, and a year of days.
- A bell lists new episodes, new files, trouble with a tracker and new versions of Moonreel. It shows the ten
  newest, and a page has all of them.
- The schedule shows a whole week, and the weeks before and after it.
- The window can be made as small as 640 by 480, and every screen fits it.

### Improved

- Lists are synced with everything an entry holds: dates, rewatches, notes if you want, tags and custom lists.
  Changes arrive within seconds, and what does not get through is tried again by itself. Before the
  first sync Moonreel shows how the lists differ, and changes nothing until you say so.
- Settings, Trackers says what waits, what failed and why, and lists the shows that are not on a tracker.
- Season folders are recognized far more often: a season in words, a part with another name on AniList, episode
  numbers that run on over the seasons, and files named only by their number.
- The controls over a playing video answer at once, and vanish as soon as the pointer rests. The player has
  more keyboard shortcuts, and each says on the video what it did.
- Scanning no longer moves anything on the page, does not run all the time while files are being
  downloaded, and does not ask AniList again for what it has answered.
- One bar at the top takes the place of the two. Corners are squarer, menus are more compact, and labels are
  left for what is out of the ordinary.
- The picture of a card grows into the page of its show, messages stack, and a theme you choose spreads
  from where you chose it. With reduced motion none of this moves.
- The app starts with less to load, pictures come in the size they are shown at, and long lists scroll with
  less work.
- The arrow keys and a controller reach everything on every screen, and the bar at the bottom names what the
  buttons do right there.

### Fixed

- Syncing no longer overwrites a list on AniList or MyAnimeList: both are read before anything is written, and a
  list that did not change sends nothing. Rewatch counts, scores and removed shows stay as you left them.
- A conflict you settle and a show you remove while a sync runs stay that way.
- A show you chose for a folder by hand stays, and a second season is no longer taken for the first one.
- A scan without a connection finds the files in all your folders. It stopped at the first one it wanted to look up.
- The first play in the built-in player could fail, or have sound without a picture.
- When the built-in player cannot play a file, it says why and offers the other players you have.
- The built-in player starts each show as it should: zoom, rotation, a loop or subtitles that were turned off
  no longer carry over from what was played before.
- Playing an extra, such as an opening, no longer marks episode 1 as watched.
- What fails now says so, on every screen, and after Retry the keyboard and the controller go on from there.
- Clearing the metadata cache no longer takes the title and cover of shows that are only on your disk.

## 0.1.0 (2026-12-28)

First alpha release of Moonreel as a local-first desktop anime library and player wrapper for
Linux x86-64. Bring your own downloaded video files: Moonreel indexes them read-only, fetches
metadata from AniList, and plays them in-window with libmpv or in external players.

### New

- Local library scanner (strictly read-only): point Moonreel at your anime folders to recognize
  TV seasons, multi-cour splits, movies, OVAs, specials and Extras without ever renaming or
  modifying your files. Includes startup auto-scan, real-time read-only folder watching, live
  scan progress in the top bar, multi-sidecar subtitle discovery, library disk stats, missing
  file cleanup, playable Extras, alternate episode cut/variant pickers, and direct playback of
  unmatched files.
- Built-in in-window libmpv player with a theater layout, mini-player mode, per-episode video
  frame thumbnails, Kitsu episode titles and synopses, AniSkip intro/outro skipping, seekbar
  chapter markers, direct audio/subtitle track pickers, external subtitle file picker, preferred
  audio/subtitle language auto-selection, transient fullscreen OSD feedback, keyboard shortcuts
  cheat-sheet, and automatic resume.
- Right-click context menu on the built-in player with cascading submenus for playback,
  chapters, audio and subtitle tracks, sync delays, subtitle sizing, aspect ratio, zoom,
  rotation, deinterlacing, hardware decoding, screenshots and a Shift+I media info overlay.
- AniList-style show overview page with a full-width banner, overlapping cover art, left
  metadata sidebar (studios, producers, source, popularity, favorites, tags), visual Relations
  cards, expandable Characters & Voice Actors, Staff, "More like this" recommendations, unwatched
  episode filter, and local episode previews.
- AniList Discover catalog and Home Popular / Upcoming rails with search, genre, format and sort
  filters plus highlighted "On disk" badges for anime already in your local library, and an "On
  disk only" Watchlist filter.
- Optional two-way progress and watchlist sync with AniList and MyAnimeList via OAuth, stored
  in the OS Secret Service keychain (with automatic private file fallback), automatic
  push-on-watch, periodic pull, and side-by-side conflict diffs. Signing in needs a client ID
  of your own and ends by pasting the answer into Moonreel.
- Optional desktop notifications when Watching shows air or new episodes appear in your library.
- Gamepad support with spatial navigation, an on-screen keyboard and controller button hints.
  Steam Deck Gaming Mode is detected; it has not been tried on a Steam Deck itself.
- Redesigned Settings screen with sidebar navigation and keyword filtering across Library,
  Playback, Players, Trackers, General, Privacy, Advanced and About.
- Responsive poster, thumbnail and player theater scaling for 2K and larger displays.

### Improved

- External player integrations (mpv, VLC, Syncplay and custom commands) now work directly with
  local library files alongside the built-in libmpv player.
- Removed all streaming scrapers, ani-cli integration and download managers so Moonreel stays
  strictly local-first.

## 2026-12-26

The first version that plays something. It runs on Linux on x86-64, has to be built from source and
needs mpv. VLC works too, with fewer controls.

### New

- Search for a show, with exact matches only or everything that is close, in sub or dub.
- Open a show to see its episodes, which ones are watched and where you stopped.
- Play an episode in mpv and pick it up later where you left it, or start it over.
- Go to the next or previous episode, or let the next one start by itself after a countdown.
- Control playback from a bar below every screen: pause, seek, volume, subtitles, speed and
  quality.
- Skip the intro, the outro or a recap with one press, in the bar or with Tab in mpv, for episodes
  whose times AniSkip knows. The seek bar shows where they are.
- The media keys and the desktop's media controls work with what plays: they show the show, the
  episode and the poster, and can pause, seek and go to the next episode.
- "Play with…" plays an episode in another player, such as VLC or Syncplay, for that one time.
  When a player fails, the bar offers the others. mpv from Flathub is found as well.
- Moonreel can start VLC and Syncplay, but not control them. An episode counts as watched there
  when the player ran long enough; otherwise Moonreel asks.
- "Play a range…" plays the episodes from one number to another, one after the other. It needs
  mpv.
- When a stream breaks off, Moonreel looks it up again and goes on at the same place.
- A show's page has its poster and its title from AniList. Both are kept, so they are there
  without a connection too, and the page says how old they are when they could not be renewed.
- When the source does not list a show under its first title, its other titles are tried too.
- Search results have posters, titles and facts from AniList. The results are
  there at once and these follow a moment later. "Check match" marks a result whose show is only a good guess.
- Recent searches are kept, and can be removed one by one or all together.
- A show's page has its facts, its synopsis, related shows and a link to its AniList page.
- Put a show on your watchlist as watching, planning, completed, paused or dropped.
- The Watchlist screen has these five lists with their counts, as posters or as rows, in five
  orders and with a filter by title.
- Give a show a score, the dates you started and finished it, how often you watched it again and
  private notes.
- History lists what you watched by day. Play an episode again from there in the version you
  watched it in, remove a single row, or clear it and choose what is kept.
- Settings are on pages for the app, playback, players, the library and privacy, each in named groups.
  A change applies at once, there is nothing to save, and most pages can be put back to how they were.
- A light theme beside the dark one, or the same as the system. Text can be made larger, and
  Moonreel can start on the screen you choose.
- Choose your player and the program it starts, give mpv extra arguments and other keys, or set
  up a command of your own for another player.
- Decide for yourself when an episode counts as watched, how long the countdown is and which
  parts are skipped by themselves.
- The Privacy page lists every place Moonreel goes online, when, and what is learned there.
- Save your library to a file, and import it on another computer. An import only adds: what is
  already there stays, and importing the same file twice changes nothing.
- Import what you watched with ani-cli. Moonreel shows first what it would add, and leaves
  ani-cli's own history as it is.
- Mark episodes as watched or unwatched, one at a time, several together or all up to one.
- Long episode lists are split into ranges, and you can jump to an episode by its number.
- When Moonreel took a result for the wrong show, the first play corrects it, says so, and
  keeps what you have watched.
- "Wrong show?" on a show's page lets you pick the right show by hand, and tells you first
  whether what you have watched moves along.
- Home opens with one show in large, with its artwork and a button that goes on where you stopped.
  Below it are what else you were watching, what airs this season day by day, what is trending and
  your watchlist. A show that waits for its next episode says when it airs.
- The pages are in a bar at the top, with the search field beside it. Browse is the page for this
  season, all of it or one day of the week, and for what is trending. A show's page has its artwork
  behind the title.
- A right click on a show's card plays it, opens it, changes its watchlist status or removes it
  from Continue watching. Shift+F10 opens the same menu from the keyboard.
- Without a connection a banner says so, and what is kept on your computer stays there to use.
- Download episodes and watch them without a connection: one, several, a range, or everything you
  have not watched. Moonreel says first how much space it takes. It needs ffmpeg. With yt-dlp
  it is faster, and a download that was stopped goes on where it was.
- The Downloads screen has the queue, which can be paused, resumed and put in another order, and
  the library with the files that are there. The queue is kept when Moonreel is closed.
- An episode that comes out shorter than it should be is not passed off as whole. Moonreel says
  so, and you can keep it all the same. It stays marked, and can be downloaded again.
- When a dub cannot be played and the sub is on your computer, or the other way round, Moonreel
  offers that one. It never switches by itself.
- Choose where downloads go, what the files are called, their quality and subtitles, how many run
  at once, how fast, and how much space is kept free.
- Close the window while episodes download, and Moonreel asks what to do: go on in the system tray,
  or pause and quit. It can remember the answer. Without a tray the window is minimised instead.
- When the downloads are done, or cannot go on, a notification says so. A click on it opens the
  Downloads screen.
- The computer does not go to sleep while something downloads. The screen still turns off and
  locks. This can be turned off in the settings.
- Moonreel can get newer versions of its engine by itself. It takes only those that are signed by the
  project, and tries a new one right after your own next search or play before it relies on it.
  A version that turns out bad is withdrawn. None has been published yet, so for now the engine
  is the one that comes with Moonreel.
- Settings has a page for the engine: which version runs, whether it works, and which others are
  there. A version can be tested, put back or pinned.
- When playing stops working because the source has changed, a banner says so and offers what
  helps. It does not appear while the source is only down.
- "Try newest ani-cli" gets the newest version straight from the ani-cli project at any time.
  Moonreel says that nobody has checked it, tests it and uses it only when the test passes. It
  runs in limited mode, until a newer checked version takes its place.
- A first start walks through a short setup: a notice about where the streams come from, the
  programs Moonreel needs, a check that it works, and importing what you watched before. Moonreel
  goes online only after you have accepted the notice.
- Settings has a page for the tools: which programs were found, where and in which version. What is
  missing comes with the command that installs it on your system and a button to copy it, or you
  choose the program's file yourself.
- Moonreel can also install its own copies of yt-dlp and ffmpeg, and update or remove them, without
  touching those of your system. It needs a list signed by the project for that. None has been
  published yet, so for now the command is the way.
- When something goes wrong, the Advanced page saves a file with what Moonreel noted, for a report.
  Addresses, keys and your folder names are taken out first, and show titles too if you want.
  Moonreel sends it nowhere.
- The Advanced page also clears the caches, resets all settings, or deletes everything Moonreel
  has stored. Finished downloads always stay.
- If Moonreel's data is damaged, it offers the newest backup or an empty start, and keeps the
  damaged file.
- The About page shows the version, what is new, and the licences of everything Moonreel is made of.
- A finished package can tell when there is a newer Moonreel. The AppImage installs it on a click,
  the other packages show where to get it. Nothing has been published yet, and a version you build
  yourself does not look for one.
- Ctrl+1 opens Home, Ctrl+2 Browse, Ctrl+3 the Watchlist, Ctrl+4 Downloads and Ctrl+5 History.
  Ctrl+Tab goes through the lists of the Watchlist, and F11 switches full screen.
