# Changelog

What changed for people who use Moonreel, newest first. The technical side is in the commits.
An entry headed by a date alone is not released yet: it gets its version with the release.

## 2026-12-30

A new Home, one catalogue to browse, pages with tabs for every show, and AniList and MyAnimeList kept in
step with your list in full.

### New

- Signing in to AniList or MyAnimeList takes one button and your browser. Before the first sync
  Moonreel shows how the two lists differ, and changes nothing until you say so.
- With an AniList account: a profile page with your statistics and favourites, a heart on shows, studios,
  people and characters, what the people you follow made of a show, a vote on recommendations, AniList's
  notifications in the bell, and the rows Recommended for you and Favourites on disk on Home.
- The profile page has a tab with what the people you follow on AniList have been watching, where you can like
  it, and one with those people.
- With a MyAnimeList account: its statistics on the profile page, the row Suggested by MyAnimeList on Home,
  and its score, rank and popularity among the details of a show.
- The window can be made as small as 640 by 480, and every screen fits it. With little room the
  pages are in one menu, and the settings are chosen from a list above the page.
- A new Home. At the top stands the show you are watching if it is on your computer, and next to it
  a few of this season, which change only when you ask. Below are rows for what is next on your
  disk, new files, the top ten of this week, what airs today from your list, shows like those
  you watched, your genres, sequels you have not started and shows to watch again.
- Choose which rows Home has and in what order, under Settings, General.
- The arrow keys move between cards, rows and buttons on every screen, and each row remembers its place.
- With a controller, the show at the top of Home follows the card you are on, X opens the list editor and
  Start the card's menu, Y on the watch screen leads to its controls, and the bar at the bottom names what the
  buttons do right there, drawn as they are on your controller.
- Browse is now one page for the whole catalogue of AniList, in place of Discover, the lists and the search
  results. Filter by genre, tag, year, season, format, status, score, episodes, length, country, what is
  on your disk and what is in your list. Coming back from a show finds the same results at the same place.
- Search from anywhere with Ctrl+K, the slash key or Y on a controller. It finds the shows on your disk
  and in your list while you type, then shows, studios and people on AniList, and the pages of Moonreel.
- Rest the pointer on a card of Home or Browse, or press I, to see what a show is about and play it from there.
  More info opens the show without leaving the page, with its first episodes on your disk.
- The page of a show has tabs: episodes, similar shows, details with rankings and scores, cast and
  staff with the voices of each language, related shows and reviews. Episodes that are out but not on
  your disk are listed too, a menu leads to the other seasons, and the trailer opens in your browser.
- Studios, voice actors, staff and characters have pages of their own with all their shows.
- My Library has filters for format, what you have watched, folder, resolution, dual audio and shows with
  episodes missing, a table, and a view of what takes up space on your disk.
- The Watchlist is now called My List. It has a table where one press marks the next episode, and Select
  moves or removes several shows at once.
- The schedule shows a whole week, and the weeks before and after it.
- A queue: Play next and Add to queue in the menu of a show or an episode, while something plays.
  Shuffle plays all episodes of a show on your disk in random order.
- A sleep timer in the player, for the end of the episode or after 15 to 90 minutes.
- The player remembers the audio track, subtitles, subtitle delay and speed of each show. The menu
  on the show's page can forget them.
- When an episode ends, the built-in player shows a picture of the next one. After the last it offers the next
  season, or three similar shows, and you can rate the show. The list next to the video can switch to other seasons.
- Statistics, from the History page: how long and how many episodes you watched, days in a row, a year of
  days, and your time by genre, studio, format and year. All of it is counted on this computer.
- One editor for everything kept of a show on your list: status, episodes, score, dates, rewatches, notes and
  more. Open it from the menu of any card, the show's page or the list.
- Rewatching is a list of its own. Playing a show you have completed asks whether you watch it again, and the
  end counts the rewatch.
- Collections of your own, as tabs of My List and rows of Home. With AniList connected they are its custom lists.
- When you finish a show without a score, Moonreel offers to rate it.
- A bell in the bar lists new episodes of what you watch, new files, trouble with a tracker and new
  versions of Moonreel.

### Improved

- A change to your list reaches AniList and MyAnimeList within seconds, also one made by hand. What
  does not get through is tried again by itself, and Settings, Trackers says what waits, what failed and why.
- AniList and MyAnimeList are now synced with everything an entry holds: dates, rewatches, the private flag,
  priority, tags and custom lists, and your notes if you turn that on. Changes to different things on the two
  sides no longer ask you, and a conflict shows what differs.
- Scores are written the way your account does it: out of 100, out of 10, as stars or as faces.
- Settings, Trackers lists the shows that are not on a tracker. Removing a show can remove it there too.
- The first sync comes shortly after the start. Lowering the progress of a show on AniList or MyAnimeList
  lowers it in Moonreel too.
- One bar at the top takes the place of the two. It is clear over the picture of a show and solid
  elsewhere. Settings and your accounts are in the menu at its end.
- The built-in player has more keyboard shortcuts: speed, single frames, looping an episode,
  chapters, audio and subtitle tracks and their delays, aspect ratio, zoom, deinterlacing and
  screenshots. Each one says on the video what it did, and the list of shortcuts is grouped.
- Chapters inside a file mark its intro, outro and recap on the seek bar without a connection.
  AniSkip is asked only for files that have none.
- Settings has a page for updates, and the Players page chooses the default player.
- The app starts with less to load: each page is loaded when you open it, or when you point at
  its link. Long rows and grids do less work while you scroll.
- Pictures are loaded in the size they are shown at, and fade in once they are there. Home, the
  library and your list open faster with many shows.
- Continue watching and History show a picture of the episode itself, and History says how much is left.
- The show at the top of Home has its story and its picture at once. The rows of Home and the results
  of Browse are kept for an hour or longer, so opening them again needs no connection.
- Leaving a long page of posters gives back most of the memory its pictures took.
- The limit on the picture cache also counts portraits and the frames of your episodes. Clearing the
  cache removes them too.

### Fixed

- Adding, scanning, removing and cleaning up folders, showing a file in its folder, loading subtitles, and the
  switches and controller buttons of the watch page say so when they fail.
- After "Retry" the keyboard and the controller go on from the title of the page on every screen.
- In the statistics, a time span that cannot be read no longer hides the choice of another.
- On the watch page the aspect ratio key gets back to the file's own ratio, the zoom key steps through 100, 110,
  125 and 150 %, and all keys keep working after a slider was used.
- An app that was full screen before a file was played is shown so on the watch page, and stays full screen after.
- The scan indicator goes away also when the scan ends while the watch page is open.
- In the list editor, choosing "Rewatching" and then something else no longer loses the episode you were at.
- A show removed from your list while a sync runs stays removed, and a conflict you settle during a sync stays
  settled.
- New entries on MyAnimeList arrive with the next sync also when AniList could not be asked about them before.
- A sign-in that was renewed while the keychain was locked is no longer forgotten once it opens.
- Clearing the history also empties the statistics that are on screen.
- Resetting the settings turns watching the folders back on at once.
- The titles of a show's later episodes no longer stay away for a week when Kitsu failed halfway.
- Playing an extra, such as an opening or a trailer, no longer marks episode 1 as watched or changes where it
  was left, and Replay plays the same file again.
- The player in the window starts each show as it should: subtitles that were turned off, a loop, zoom,
  rotation and the like no longer carry over from what was played before.
- With skipping by itself on, a start in the middle of an opening is skipped too in the player in the window.
- Episodes named only by their number (01.mkv, Show 01.mkv, Show E01.mkv) are recognized as episodes. They were
  taken for movies, and a whole season for one episode. The next scan reads the names again.
- Clearing the metadata cache no longer takes the title and cover of shows that are only on your disk.
- A folder inside a library folder, or around it, can no longer be added: both would claim the same files.
- Folders whose files are gone no longer stay under Unmatched.
- Without a connection a scan still finds the files in all your folders. It stopped at the first folder
  it wanted to look up.
- A show you chose for a folder by hand stays, also when a scan runs at that moment.
- A folder with a second season is no longer taken for the first one when AniList does not answer. It waits
  under Unmatched and is tried again by the next scan.
- The sign that a scan runs goes away when the scan fails, and a folder added in the settings is scanned at once.
- The built-in player waits until it can show a picture before it starts a file. The first play could fail,
  or have sound without a picture, above all on a slow computer.
- When the built-in player cannot play a file, it says why and offers the other players you have.
  It showed its controls and nothing else.
- The built-in player notices the end of an episode, so the next one is offered and started.
- A change made in the same second as a sync is sent to your trackers. It could be lost.
- The report for a problem, the player and Wrong show no longer speak of streams, sources and downloads,
  which Moonreel does not have.
- On the watch screen, the shows beside the video have the titles you chose in the settings, and the player's
  controls no longer lie over the title when the page is scrolled.
- With reduced motion, nothing turns or slides any more but the sign that something is waited for.
- A folder that was not matched to a show opens on a page of its own from the player bar. It said that
  there was no such show.
- The next airing of a show you are watching stays up to date without opening its page.
- The frame of an episode is made again after its file has been replaced.
- Syncing no longer overwrites a list on AniList or MyAnimeList: both lists are read before
  anything is written, and a list that did not change sends nothing.
- Rewatch counts are no longer reset, scores are no longer cleared while their sync is off, and
  a show that was removed from a list stays removed.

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
