# 16. Roadmap

Changed on 2026-12-29. Version 0.1.0, of 2026-12-28, has the scanner, the player in the
window, the players outside it, AniList's catalogue, sync with two trackers and a controller
mode. What follows gives it a cinema layout ([D13](17-decisions.md)), the fullest account
integration ([D7](17-decisions.md)), a layout for every window size, and speed that is
measured.

```
A True ground ─► B Foundations ─► C Cinema interface ─► D Accounts ─► E Finish
```

The stages are done in this order ([G14](17-decisions.md)). Each part of one leaves the app
working and changes its documents with it ([G84](17-decisions.md)). The IDs are those of the
[feature list](01-product-scope.md#feature-list).

**Where it stands on 2026-12-30:** every part of the five stages is built. What is left needs a
person, an account or a machine:

- The clients of AniList and MyAnimeList have to be registered, and their IDs built in. Until then
  everybody who signs in needs a client ID of their own ([08](08-metadata-and-trackers.md)).
- Nothing has been tried with a real account, on a Steam Deck or with a screen reader. The
  [release checklist](15-testing.md#release-checklist) has these.
- Three limits are not met: the frames of the longest row of Home, and the memory of Home and of
  a grid of 2,000 shows. [15](15-testing.md#measured) names what is known of them.
- The end-to-end flows have not run in CI.
- "Wrong show?" cannot give a show another entry when version 0.1 did not address it
  ([08](08-metadata-and-trackers.md#wrong-show)).

## Stage A. True ground

- **Sync loses nothing** (F-TRK-2): built. It came before everything else that touches
  the app, because lists were being overwritten: MyAnimeList's list was never read before
  it was written, rewatch counts were reset, scores were cleared when their sync was off,
  and shows that were removed came back.
- What the streaming engine and the downloads left behind goes: from the host, the
  database, the interface, the texts, the scripts and the project skills.
- Every document describes the app as it is.

**Done when:** syncing a list that nobody changed sends no write to either tracker; no code
of the engine or the downloads is left, and no document describes them as if they were
there; and every command, event, setting and error code that a document names exists in the
code, and the reverse.

## Stage B. Foundations

- The design system for the cinema layout: tokens, layout classes, and the new building
  blocks, all shown in the gallery.
- One bar at the top, and a layout for every window from 640×480 up (F-UI-6).
- Speed: screens that load when they are opened, pictures in the size they are shown at,
  and lists that cost one query however long they are.
- A script that measures, and limits that later work is held to ([G85](17-decisions.md)).

**Done when:** no control is cut, covered or out of reach of the Tab key at 640×480,
960×600, 1280×800 and 2560×1440; the script that starts the app is no larger than 450 kB
(1,160 kB before); and the measured times stand beside their limits in
[15](15-testing.md).

## Stage C. Cinema interface

- The data for it: rows, a week of airings, full filters, statistics of a show, studios and
  people.
- Cards, rows, preview and quick view (F-CARD-2 to F-CARD-5).
- Home with a billboard and rows that can be arranged (F-HOME-5 to F-HOME-8).
- One catalogue, search from anywhere, a calendar, and pages for studios and people
  (F-DISC-3 to F-DISC-6).
- The show page with tabs (F-SHOW-7 to F-SHOW-10).
- My Library, the list and the history in the same layout (F-LOC-7, F-LOC-8, F-LIB-9,
  F-LIB-10).
- Around the video: up next, the end of a show, a queue, a sleep timer, tracks remembered
  for each show (F-PLAY-12 to F-PLAY-15).
- Statistics from the local history, and a notification centre (F-LIB-11, F-LIB-12).

**Done when:** every feature named here is `built`; Home keeps to its limits with a library
of 2,000 shows; Back from a show finds the same results at the same place; and the local
rows, the library and playback work without a connection.

## Stage D. Accounts

- Sync that is prompt, keeps to the limits of each service, and can be seen (F-TRK-3).
- Sign-in with one click (F-TRK-4). It is built; the clients that are built in have still to be
  registered with AniList and MyAnimeList.
- The full entry on both sides, with score formats, rewatching, collections and one list
  editor (F-TRK-5, F-TRK-6, F-LIB-6 to F-LIB-8).
- What an AniList account adds: profile, favourites, recommendations, notifications and the
  activity feed (F-TRK-7 to F-TRK-11).
- What a MyAnimeList account adds: statistics, suggestions and scores (F-TRK-12).

**Done when:** a change to any field of an entry arrives on the other side, in both
directions; a conflict shows both sides and either can be kept; a failed change is sent
again by itself; and without an account the interface shows none of it outside the settings.

## Stage E. Finish

- Every screen from a sofa: rows that remember their place, arrow keys that do what the
  gamepad does, real button symbols (F-UI-7).
- Motion, accessibility and worst-case data checked on every screen, in both themes, at
  150 % text.
- End-to-end flows for the new interface and for both trackers, and the notes for a release.

**Done when:** a gamepad alone reaches Play on Home, a filter in the catalogue, an episode
on a show page and a score in the list editor; every finding of the checks is fixed or
listed with its reason; the flows pass; and every limit is met or named.
