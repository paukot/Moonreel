# 4. Local library (`crates/library`)

Moonreel is a local-first anime library. Users configure one or more root folders on disk
(for example `/run/media/kamu/data/Downloads/`) and Moonreel scans them **strictly
read-only** to discover video files, classify episodes/movies/extras, and match them to
AniList entries.

## Core invariants

1. **Strictly read-only.** Scanning, parsing and matching never rename, move, create or
   delete files inside any library root. Torrent seeding and personal folder hierarchies
   stay completely intact ([G70](17-decisions.md)).
2. **No `tauri` dependency.** `crates/library` is pure Rust with async I/O and SQLite via
   `crates/storage` ([G51](17-decisions.md)).
3. **Offline resilience.** Once files are indexed, browsing **My Library**, viewing cached
   show pages and playing local files require zero network access.

## Pipeline overview

```
Library Roots (SQLite: library_roots)
   │
   ▼  1. Walk & Fingerprint (scanner.rs)
Detected video files (.mkv/.mp4/.webm/.avi/.m4v) + sidecar subtitles (.ass/.ssa/.srt/.vtt)
   │  Skip unchanged (path, size_bytes, mtime_unix); mark vanished files as missing
   ▼  2. Parse & Classify (parser.rs)
Parsed tokens: release group, cleaned title, season/part, episode (incl. 13.5),
               variant ("color"), year, resolution, codec, audio/sub tags, kind
   │
   ▼  3. Group into Local Groups (scanner.rs)
Leaf season folders, multi-cour subfolders, or standalone root movie files
   │
   ▼  4. Batch AniList Match & Relation Resolution (matcher.rs)
Batch title lookup via crates/catalog → score candidates → traverse AniList relations
for Season 2 / Part 2 / Movie N / OVA → assign confidence tier (Matched / NeedsReview / Unmatched)
```

## Supported real-world naming patterns

The parser (`crates/library/src/parser.rs`) is designed and tested against real anime
release structures:

| Pattern | Example | Expected parse |
| --- | --- | --- |
| Standard season folder + Romaji files | `Secrets of the Silent Witch S01 1080p Dual Audio WEBRip DD+ x265-EMBER/[EMBER] Silent Witch - Chinmoku no Majo no Kakushigoto - 03 V2.mkv` | Group title from folder (`Secrets of the Silent Witch`, S01) + file fallback; ep `3`, `1080p`, `Dual Audio`, `x265`, group `EMBER` |
| Nested multi-cour + `Extras/` | `86/86/[DB]86_-_01_(Dual Audio_10bit_BD1080p_x265).mkv` and `86/86 Part 2/...` | Two separate groups (`86` S1 and `86 Part 2` → AniList sequel); `Extras/` files tagged `kind = Extra` |
| Multi-season / OVA / Movie mega-pack | `SNAFU S01-S03+OVA .../` or `[Judas] Mob Psycho 100 (Seasons 1-2 + OVA + Specials).../[Judas] Mob Psycho 100 S2/...` | Leaf folders grouped per season/OVA/movie and resolved via AniList `relations` |
| Combined franchise folder | `Ef - A Tale of Memories + Melodies/ef A Tale of Melodies/...` | Leaf folder title (`ef A Tale of Melodies`) takes precedence over combined parent |
| Alternate episode cuts & decimals | `... - S01E10.mkv` + `... - S01E10 - color.mkv`; `... - S01E13.5.mkv` | Both files kept under ep `10` (with variant `color` on the second); decimal ep `13.5` preserved |
| Dot- and underscore-separated names | `Chainsmoker.Cat.S01.1080p.NF.WEB-DL...`, `[Cleo]Fugou_Keiji_Balance_Unlimited_-_08_...` | Separators normalized to spaces before token stripping and matching |
| Standalone root movies | `Colorful.Stage.The.Movie.A.Miku.Who.Cant.Sing.2025.1080p...mkv`, `[WHP] Bâan -The Boundaries of Adulthood.mkv`, `Mahou Shoujo Madoka★Magica Movie 3 - Hangyaku no Monogatari.mkv` | Each standalone root video becomes its own `Movie` group (no episode number required) |
| Part-split single season | `[ToonsHub] Frieren - Beyond Journey's End S01 [2160p] [Part 1]` | Matches Season 1 of Frieren; merges naturally if a Part 2 folder is added later |

## Grouping rules

- **Standalone video at a root** (no enclosing show folder): forms a single-file `LocalGroup`
  with `inferred_kind = Movie` (unless an explicit `SxxExx` or episode number is present).
- **Leaf folder containing videos**: forms a `LocalGroup`.
  - If the folder is named `Extras`, `Bonus`, `NCOP`, `NCED`, `Specials`, `PV`, `CM`,
    `Menus`, or `OVA`/`OVAs`: its files are attached to the **parent** show/season group
    with `kind = Extra` or `Ova` (unless an OVA folder clearly maps to its own AniList OVA
    entry).
  - If a parent folder contains multiple distinct season/cour/movie subfolders (e.g.
    `86/86` and `86/86 Part 2`, or `Mob Psycho 100 .../S1` and `S2`), each season subfolder
    is its own `LocalGroup` so each resolves to its exact `anilist_id`.

## Matching & confidence tiers

For each unlinked `LocalGroup` (where `manual = 0`):

1. **Candidate search**: Query AniList in batches of up to 10 titles using `crates/catalog`
   (`by_titles`). If the folder title yields no strong match, fall back to the cleaned
   filename title.
2. **Scoring**: Combine normalized token-set similarity (`strsim` + Unicode normalization)
   with bonuses/penalties for:
   - Matching `year` (e.g. `(2025)`, `(2026)`).
   - Matching `format` (`MOVIE` for standalone movie files; `TV`/`ONA` for multi-episode
     folders).
   - Matching episode count (local episode count `<=` AniList `episodes_total`).
3. **Relation traversal**: If the group specifies `Season N` (`N > 1`), `Part N`
   (`N > 1`), `Movie N`, or `OVA`, fetch the base match's `relations` and walk `SEQUEL` /
   `SIDE_STORY` chains to select the exact AniList entry for that season/part/movie.
4. **Tiers**:
   - `matched` (score >= 0.85): Linked automatically.
   - `needs_review` (0.65 <= score < 0.85): Linked provisionally; UI shows a subtle
     "Check match" badge.
   - `unmatched` (score < 0.65 or no candidates): Kept in `local_groups` with
     `anilist_id = NULL`. Surfaces in **My Library → Unmatched** where the user can pick
     the AniList entry in one click (`manual = 1`, never overwritten by rescans) or play
     the local files directly.

## Sidecar subtitles

When scanning a video file `foo.mkv`, the scanner checks the same directory for matching
subtitle files (`.ass`, `.ssa`, `.srt`, `.vtt`) whose stem equals `foo` or starts with
`foo.` (for example `foo.en.ass`, `foo.eng.srt`). The first matching sidecar is recorded
in `local_files.sidecar_path` and passed automatically to `mpv` on playback.
