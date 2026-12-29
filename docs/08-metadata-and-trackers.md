> **2026-12-28 Local-Library Pivot:** AniList GraphQL is the primary metadata API for both
> local library matching (`crates/library`) and Miruro-style catalog discovery (Spotlight,
> Trending, Top Airing, Most Popular, Upcoming, filtered Discover, weekly Schedule).
> `idMal` is stored for AniSkip. Two-way OAuth tracker sync (AniList, MAL, Kitsu) is
> deferred to a follow-up phase after the local library and watch history are complete.

# 8. Metadata and trackers

Moonreel talks to four services besides the source site. None of them is contacted by
ani-cli; all requests come from Rust.

| Service | Used for | Account needed | Status of the facts below |
|---|---|---|---|
| AniList | Catalog (posters, show data, trending, season, airing), and tracker | Only for tracking | Terms, rate limit and sign-in flows read from AniList's docs repository on 2026-12-25 |
| AniSkip | Intro, outro and recap times | No | Endpoints read from its OpenAPI file on 2026-12-25 |
| MyAnimeList | Tracker | Yes | Sign-in details read from MAL's authorisation page and API agreement on 2026-12-25; list endpoints from memory |
| Kitsu | Tracker | Yes | **From memory**; Kitsu's docs could not be fetched. Verify before building ([appendix B](appendix-b-open-spikes.md)) |

## AniList as the catalog

Endpoint: `POST https://graphql.anilist.co` with a JSON body `{query, variables}`.
Public data needs no token.

### Rate limit

AniList's documented limit is 90 requests per minute, but its docs currently state a
degraded limit of **30 per minute**. Responses carry `X-RateLimit-Limit` and
`X-RateLimit-Remaining`; a 429 carries `Retry-After` and `X-RateLimit-Reset`. Clients that
ignore 429s may be blocked.

Moonreel's limiter (one for all AniList traffic, catalog and tracker):

- A token bucket of **20 requests per minute**, burst 5.
- If a response shows `X-RateLimit-Remaining` ≤ 3, pause for 60 seconds.
- On 429: stop all AniList requests for `Retry-After` seconds (60 when the header is
  missing, at most an hour), then send the request once more. A second 429 is
  `catalog.rate_limited`, and the page asks again when the wait is over.
- Requests triggered by what the user is looking at jump ahead of background refreshes.
- Several lookups are combined into one request with GraphQL aliases wherever possible.
  AniList may count each alias as a request of its own (seen once,
  [S21](appendix-b-open-spikes.md#s21-small-api-facts)), so aliases save round trips and
  perhaps no budget.

### What is fetched

Every listing and title search includes `isAdult: false` in its filter
([G9](17-decisions.md)). Lookups by ID cannot be filtered that way without losing the
answer, so they read the `isAdult` flag instead: nothing AniList says of an adult-flagged
entry is stored, and a search result or watchlist import that points at one is dropped from what
is shown. For a search result the answer is `hidden`. IDs that are flagged, or that AniList does
not know, are remembered for 24 h in memory and not asked about again.
A row that was stored before AniList flagged its show is removed, and its pictures with it.
A row that holds the ID and the flag takes its place, so that Watchlist and its counts, Home and
History leave the show out, also when the library names it only later (an entry, a mark or a
sitting). Where the library names it already, the row keeps its name too. Nothing of the user's
is deleted, and an export still holds the show. The show comes back when AniList answers about it
without the flag. A flagged row that nothing of the user's refers to goes after 90 days, as other
rows do. Of a show's relations,
only anime that are not flagged are kept. One `Page` holds at most 50 entries, so a
longer list of IDs is split over several requests.
List-level fields: `id idMal title{romaji english native} synonyms format status episodes
duration season seasonYear averageScore genres coverImage{large extraLarge color}
nextAiringEpisode{episode airingAt} isAdult`. Detail-level adds: `description(asHtml:false)
bannerImage startDate{year month day} endDate{…} relations{edges{relationType
node{id type format isAdult title{romaji english}}}}`.

| Need | Query |
|---|---|
| Home: trending | `Page(perPage: 20) { media(type: ANIME, sort: TRENDING_DESC, isAdult: false) {…} }` |
| Home: this season | `Page(perPage: 50) { media(type: ANIME, season: $season, seasonYear: $year, sort: POPULARITY_DESC, isAdult: false) {…} }` |
| Home rails together | One request with both selections aliased |
| Show page | `Media(id: $id, type: ANIME) { …detail }` |
| Bridge-mode search results | `Page(perPage: 50) { media(id_in: $ids, type: ANIME) {…} }` |
| Title lookups (fallback mode, re-match) | `Page(perPage: 8) { media(search: $title, type: ANIME, isAdult: false) {…} }`, up to 10 aliased per request |
| Airing day filter | Derived from `nextAiringEpisode.airingAt` of the season list; no extra request |
| Retry of the offline banner | `GenreCollection`: only whether an answer comes is used |

Season: winter is January–March, spring April–June, summer July–September, fall
October–December, from the user's local date.

Descriptions come as text with occasional HTML tags and "(Source: …)" lines; strip tags,
convert `<br>` to newlines, and render as plain text only. The source line itself stays:
it credits the text.

### Freshness

The cache answers first. `catalog_show` and `catalog_home` return what is stored, with
when it was fetched and whether it is out of date
([07](07-data-and-storage.md#caches-and-their-limits)). The page then asks again with
`refresh`, which asks AniList only for what is out of date. Home does the same with
`catalog_show` for the one show it features: AniList's lists have no description and no banner, and
`catalog_home` gives them only for a show whose details are stored.

### Images

`coverImage.extraLarge` is used on show pages, `large` on cards, `color` as the
placeholder background while loading. Images are fetched by Rust, cached, and served to
the page through `moonreel-img://` ([03](03-architecture.md#images)). A picture is
downloaded once, and kept only when it is at most 8 MiB and its content is JPEG, PNG,
GIF, WebP or AVIF.

### When AniList is unreachable

- Cached shows render from the database.
- Search results render as text rows with a neutral placeholder poster and remain
  playable.
- Home keeps its local rails, and those from AniList as they are cached, with an inline
  note and Retry.
- Nothing blocks playback.

## Matching a source result to AniList

Everything in Moonreel's library is keyed by AniList ID.

The page has its results from the engine first and shows them; what this section finds
arrives behind them, with `catalog_match_results`. That call always answers: after 10 s
without AniList, at once when AniList asks for a pause that lasts longer, also in the middle of
the call, and at once when a newer search takes over. It then gives the IDs and whatever the cache holds, and says that it is not
`complete`. Asking again goes on from there. One call asks about at most 20 titles, because
AniList may count each title as a request. The page asks again as often on each visit of a list
as its titles take, waits out a pause for as long as the answer names (`retry_after_s`), at
most three times a visit, and keeps what an earlier answer said of a result where a later one
says nothing.

**Bridge mode:** search results carry the AniList ID. No matching. The show data is
fetched by ID.

**Fallback mode:** results carry a title only.

1. Normalise both sides:
   - Unicode NFKC, lower case, no accents on Latin letters. Apostrophes vanish, `&` is
     `and`, `×` is `x`, all other punctuation is a space, except inside `2.0` and `1/2`.
     The word `the` is dropped, and so is a trailing `(tv)`, `(dub)` or `(sub)`. A word is
     parted where letters and digits meet: `PERSONA5` is `persona 5`, and `×2` and `x2` are
     `x 2`.
   - Season, part and year are taken out of the words and kept as numbers. `2nd season`,
     `second season`, `season II` and `s2` are season 2. `part 2` and `cour 2` are **part 2,
     not season 2**, so "season 3 part 2" stays apart from "season 3". In "the 3rd part 5" the
     marker takes the number after it. A year counts at the end only, with or without brackets.
   - Without such a marker, a number from 1 to 20 or a Roman numeral from II to IX that stands
     alone is the season ("Overlord II", "Psycho-Pass 2"), and so is "the 3rd" at the end
     ("Lupin the 3rd"). Not as the first word, and not after "movie", "OVA" and the like.
   - The signs after the last word are kept apart from the words ("K-ON!" and "K-ON!!"),
     without brackets, quotes and dashes.
2. Ask AniList for candidates by title (query above).
3. Score each candidate by the best of its romaji, English and synonym titles. The score is
   the likeness of the words times the lowest factor that applies.

   **Words.** Equal words, spaces aside, are 1.0. Otherwise each word is paired with an equal
   one or, if neither holds a digit, with one at least 0.8 alike (normalised
   Damerau-Levenshtein), in any order. The likeness is the letters of the paired words, times
   how alike they are, by the letters of both titles. When a word is left over on either
   side, the likeness is multiplied by 0.9, or by 0.7 if such a word holds a digit. The usual
   token-set ratio is not used: it gives a title and its sequel ("Title", "Title Zoku") 1.0.

   | What differs | Factor |
   |---|---|
   | Another season, no season being the first; or years more than one apart | 0.7 |
   | The same season but another part, no part being the first | 0.8 |
   | A respelt word, while another candidate has it as the source writes it | 0.8 |
   | "Part 2" on one side and "season 2" on the other, with nothing else | 0.85 |
   | The source ends in signs, and the candidate's title does not end in the same | 0.9 |
   | The source has a year and names a later season, and AniList's year is later still | 0.9 |
   | Only the source says "season 1", "part 1" or a year; or the years are one apart | 0.94 |
   | Only the candidate says so | 0.97 |
   | None of these | 1.0 |

   Where the candidate's title has no year, a year in the source's title is compared with
   AniList's `seasonYear`. For a later season that is a later year than the one that names the
   show ("Fruits Basket (2019) Season 3"), hence the row of its own.

   So a leftover word, another season, another part, other signs or a year further off rules a
   sure match out. The 0.97 lies within the 0.05 of the table below: "Fruits Basket" is a near tie between
   the show of 2001 and "Fruits Basket (2019)". The factors and the limits are proven by the
   corpus ([15](15-testing.md#catalog-and-trackers)) and change only together with it.

   **Known limits.** They matter only when AniList does not offer the right show, and the first
   resolve corrects them (step 5):
   - A source title **without** signs at its end is sure of a show that has some: "K-On" is
     "K-ON!", but "Nisekoi" is also "Nisekoi:", the second season. Signs inside a title, a
     trailing `(tv)` and a year that only AniList's title has are not a doubt either.
   - A long title with one word respelt is sure, so a show whose name differs by a letter can
     pass for it.
4. Decide:

   | Best score | Result |
   |---|---|
   | ≥ 0.92 and at least 0.05 ahead of the runner-up | Matched: `verified = 0`, `confidence = score`, `needs_check = 0` |
   | 0.75–0.92, or a near tie (less than 0.05 ahead, at 0.75 or more) | Tentative match: `verified = 0`, `confidence = score`, `needs_check = 1`. In a tie it is the show with a title spelled as the source spells it, but for letter case, or else the first in AniList's order. Shown with a small "Check match" mark that opens the re-match dialog |
   | < 0.75, or AniList unreachable | Unmatched: a row in `unmatched_shows`, shown with the source title and a placeholder poster, still playable |

   The mark is stored, because `confidence` cannot say it: of two candidates at 0.97 and
   0.96 the better one is still a guess. It goes when a resolve confirms the ID or the user
   chooses a match. A guess never replaces an address that is verified or was chosen by the
   user.

   A search with a single result does not tell its title, only what was searched for. Such a
   match is tentative, however well the two agree.

   A guess is written when the user opens or plays the result (`catalog_open_result`), not for
   every result of a search. In this order:

   1. The address is verified or was chosen by the user: the result opens as the show it
      belongs to. The user's word comes before the source's, and both before the guess. The
      results of a search and a show looked up by its address follow the same order.
   2. The guessed show has another address at this source that is verified or chosen. If the
      result has the same title and comes from another search, it is that show, found again. If
      not, one of the two is wrong: the result opens under its local ID, and the first resolve
      decides. Two results of one search are two shows, however alike their titles, and a title
      that is not known is like no other.
   3. Otherwise the guess is kept. A new address for a guessed show starts anew: its episode
      list goes, and only what is recorded from then on came with it.
5. **Self-correction.** The first resolve of any episode reveals the true AniList ID
   through ani-cli's history file ([04](04-engine-ani-cli.md#fallback-mode)). If it
   differs from the guess, Moonreel moves what was recorded under the wrong ID to the
   right one, stores the address there with `verified = 1`, and shows a toast ("Matched to
   <title>"). A match with `manual = 1` is left alone, and so is an ID that was not guessed:
   there the address is wrong, not the ID.

   What moves: `watch_progress`, `history_events`, `source_refs`, `source_episodes`,
   `library_entries`, `continue_hidden` and `downloads`, in one transaction. Where both IDs have a row,
   the newest `updated_at` wins, per episode for progress; a watched mark, a history row and
   the user's notes are never lost, and a show that is `completed` or `dropped` under the right
   ID stays so when the wrong one says `watching`. Whether the show is completed is judged
   again by the right show's episodes, so its AniList data is stored first. Column by column:
   [07](07-data-and-storage.md#rules-the-schema-cannot-express) ([G56](17-decisions.md)).

   What does not move: anything under an ID that the user knew before the guess. If a row in
   the library, the history, the progress or the downloads is older than the guess, the ID has a verified
   address at any source or a chosen one at another source, or an import has brought rows
   under it (it names its shows by AniList ID, whatever their dates), it is a show in its own
   right, and only the address moves ([G57](17-decisions.md)).

   AniList's data of the right show comes first, because it can take a while. Then the running
   playback session is told, and the rows and the confirmed address change in one transaction,
   which looks again whether the wrong ID still has the resolved address as a guess. If it has
   not, only the address is confirmed. So a correction that was cut off has changed nothing and is
   done by the next resolve. A session that plays the show goes on and saves under the right ID,
   and the player is told a second time after the change, for a session that began in between.

By the time a playback session reaches the Loading state, the AniList ID is known in both
modes. If it is not (a history line without an `al:` ID), playback continues, nothing is
recorded, and a toast (`player.progress_not_saved`, once per session) says progress cannot be
saved for this show.

### Shows that are not identified yet

A fallback-mode result that title matching left unmatched lives only in
`unmatched_shows`, under a local ID, and its page is `/show/local/:localId`.

| The user wants to | What happens |
|---|---|
| See the episode list | Works. The list is held in memory for the session, keyed by the local ID; it is not stored |
| Play an episode | Works. The resolve reveals the AniList ID (step 5 above); from then on the show is an ordinary one |
| Download, add to the watchlist, mark watched | Moonreel **identifies the show first**: `catalog_identify` resolves the first listed episode (links discarded) to learn the AniList ID, then carries on with the action. The button shows "Identifying…" meanwhile |
| Any of these when no ID can be learned | The action is refused (`catalog.not_identified`) with "This show could not be identified, so it can be played but not tracked or downloaded", and [Match to AniList] opens the re-match dialog on the show's page, also when the page was left meanwhile |

`catalog_identify` asks for the preferred version, and once more for the other one when the source
has no link for the first: sub and dub of a show have the same ID. With neither, the ID cannot be
learned.

When the ID becomes known: a `shows` row is created (from AniList, or as a stub holding
only the ID and the source's title, in `title_romaji` with `fetched_at = 0`, when AniList is
unreachable, to be filled in later),
the source ref is stored with `verified = true`, every `unmatched_shows` row that leads to
the show is deleted, and the page replaces its route with `/show/:anilistId` without adding a history entry.
The in-memory episode list moves with it.

**Re-match ("Wrong show?")** on the show page offers two fixes: pick a different AniList
entry (search by title), or pick a different source result (engine search). Either sets
`manual = 1` on the source ref, which stops automatic changes to it. Another AniList entry
takes along what a correction would (step 5). If that entry had another address, this one replaces it,
and only the downloads the entry had before start over. Another source result leaves the show and what is
recorded about it as they are, and changes only its address; its downloads that are not completed
start over ([06](06-downloads.md#the-queue)). For a show under a local ID
"Match to AniList" gives it the chosen ID. If the show with that ID had another address, this
one replaces it, and its downloads start over in the same way. Another source result is simply
another show there.
Another AniList entry needs an address to keep the choice with. When the show has none, as after a
correction that came first, the answer is `engine.result_shifted`, and the page asks for a new
search.

## AniSkip

Base URL `https://api.aniskip.com`. Community-run; treat it as optional.

```
GET /v2/skip-times/{malId}/{episodeNumber}
      ?types=op&types=ed&types=mixed-op&types=mixed-ed&types=recap
      &episodeLength={seconds, or 0 if unknown}
```

- `malId` is AniList's `idMal`. A show without one gets no skip times.
- `episodeNumber` is the integer episode number; fractional episodes are not asked for.
- Answer: `found` and a `results` array whose items have `interval.startTime`,
  `interval.endTime`, `skipType`, `skipId`, `episodeLength`
  ([S21](appendix-b-open-spikes.md#s21-small-api-facts)). A "not found"
  answer and any HTTP error are both treated as "no segments", but an error is not cached.
- `episodeLength` is 0 when a session starts, because the length is not known yet. When the
  file's duration is known and a returned `episodeLength` is more than 5 s off, Moonreel asks
  once more with that duration, in whole seconds, and uses the answer if it is not empty. It
  asks once for each length until the stored times are replaced. A request that failed does not
  count.
- With `playback.skip_times` off nothing is asked.
- Timeout 5 s. Fetched when a session starts, in parallel with loading; never delays
  playback.
- Cached in `skip_times` ([07](07-data-and-storage.md#caches-and-their-limits)).
- How segments are used: [05](05-player.md#skip-segments-aniskip).
- Moonreel does not submit or vote on skip times.

## Trackers

### The interface

```rust
#[async_trait]
pub trait Tracker {
    fn id(&self) -> TrackerId;                       // Anilist | Mal | Kitsu
    fn begin_login(&self) -> LoginStart;             // URL to open, or a form to show
    async fn finish_login(&self, payload: LoginPayload) -> Result<Account, TrackerError>;
    async fn refresh(&self) -> Result<(), TrackerError>;
    async fn fetch_list(&self) -> Result<Vec<RemoteEntry>, TrackerError>;
    async fn fetch_entry(&self, media_id: &str) -> Result<Option<RemoteEntry>, TrackerError>;
    async fn resolve_media(&self, show: &ShowIds) -> Result<Option<String>, TrackerError>;
    async fn upsert(&self, media_id: &str, entry: &EntryPatch) -> Result<RemoteEntry, TrackerError>;
    async fn delete(&self, entry: &RemoteEntryRef) -> Result<(), TrackerError>;
}

pub struct RemoteEntry {
    pub media_id: String, pub entry_id: Option<String>,
    pub anilist_id: Option<AnilistId>, pub mal_id: Option<MalId>,
    pub status: Status, pub progress: u32, pub score: Option<u8>,   // score on Moonreel's 0-100 scale
    pub started_on: Option<Date>, pub finished_on: Option<Date>,
    pub rewatches: Option<u32>, pub rewatching: bool,   // None: the service did not say
    pub updated_at: Option<i64>,
}

pub enum Change<T> { Keep, Set(T) }

pub struct EntryPatch {
    pub status: Status, pub progress: u32,
    pub score: Change<Option<u8>>,                   // Set(None) takes the score away
    pub started_on: Option<Date>, pub finished_on: Option<Date>,
    pub rewatches: Change<u32>,
    pub rewatching: bool,                            // the entry is rewatched there, and stays so
}
```

A field of a patch that is `Keep` is left out of the request, and the service keeps what
it has. No client fills such a field with a zero or an empty value. `upsert` answers with
the entry as the service holds it afterwards, not with what was sent.

### Status and score mapping

| Moonreel | AniList | MyAnimeList | Kitsu |
|---|---|---|---|
| `watching` | `CURRENT` | `watching` | `current` |
| `planning` | `PLANNING` | `plan_to_watch` | `planned` |
| `completed` | `COMPLETED` | `completed` | `completed` |
| `paused` | `PAUSED` | `on_hold` | `on_hold` |
| `dropped` | `DROPPED` | `dropped` | `dropped` |
| (rewatching) | `REPEATING` | `watching` with `is_rewatching` | `current` with `reconsuming` |

Moonreel has no rewatching status. A remote "rewatching" entry is read as `watching` with
`rewatching = true`. A push neither starts nor ends a rewatch: for an entry that is being
rewatched, `watching` is sent to AniList as `REPEATING`, and `is_rewatching` is never
sent to MyAnimeList, which keeps it as it is.

| Score | Moonreel stores | To AniList | To MyAnimeList | To Kitsu |
|---|---|---|---|---|
| Scale | 0–100, `NULL` = unscored | `scoreRaw` 0–100 | 0–10 integer, 0 = unscored | `ratingTwenty` 2–20, `null` = unscored |
| Convert | | as is | `round(score / 10)` | `max(2, round(score / 5))` |
| Read back | | `score(format: POINT_100)` | `score × 10` | `ratingTwenty × 5` |

The UI shows scores as 0–10 in half steps. Because MyAnimeList holds whole numbers only, a
score that was pushed and reads back within the rounding error of the local value is not
treated as a remote change.

### Service details

**AniList**

- Register an API client in AniList's developer settings to get a client ID.
- Sign-in, primary: the implicit grant. Open
  `https://anilist.co/api/v2/oauth/authorize?client_id=<id>&response_type=token` in the
  browser; AniList redirects to the client's registered redirect URI with the access
  token in the URL fragment. Redirect URI: `moonreel://auth/anilist`.
- Sign-in, fallback: if the deep link does not arrive within 2 minutes (or the OS drops
  the fragment), show a field "Paste the token shown by AniList" and register a second
  client whose redirect URI is AniList's own token-display page. Whether both paths work
  as described is spike S9.
- The authorisation-code grant needs a client secret and is not used; a desktop app
  cannot keep one.
- Tokens are long-lived and there is no refresh flow (from memory: one year). On a 401,
  mark the account as "needs sign-in".
- Calls (header `Authorization: Bearer <token>`):
  - Who am I: `Viewer { id name avatar { medium } mediaListOptions { scoreFormat } }`.
  - List: `MediaListCollection(userId: $id, type: ANIME) { lists { entries { id mediaId
    status progress score(format: POINT_100) repeat updatedAt startedAt{year month day}
    completedAt{year month day} media { idMal } } } }`.
  - One entry: `MediaList(userId: $id, mediaId: $mediaId, type: ANIME)` with the fields
    of an entry above. AniList answers "Not Found" (status 404) when the list has none.
  - Write: `SaveMediaListEntry(mediaId:, status:, progress:, scoreRaw:, startedAt:,
    completedAt:, repeat:)`. The variable of a field that is to stay is not sent, which
    leaves its argument out.
  - Delete: `DeleteMediaListEntry(id:)`.
- `media_id` is the AniList ID itself.

**MyAnimeList**

- Authorisation: `https://myanimelist.net/v1/oauth2/authorize` with `response_type=code`,
  `client_id`, `state`, `code_challenge` (43–128 characters), `redirect_uri`
  (`moonreel://auth/mal`). MAL supports only the `plain` PKCE method, so the challenge
  equals the verifier.
- Whether MAL accepts a custom-scheme redirect is not confirmed (spike S11). The fallback
  is a loopback redirect, `http://127.0.0.1:<port>/callback`: during sign-in only, the
  host listens on that port for one request, checks `state`, answers with a page that
  says "You can close this tab", and stops listening.
- Token: `POST https://myanimelist.net/v1/oauth2/token` with `grant_type=authorization_code`,
  `code`, `code_verifier`, `client_id`, `redirect_uri`. A client registered without a
  secret sends none.
- Refresh: `grant_type=refresh_token`. MAL's page is inconsistent about the access-token
  lifetime (one hour in a table, about 28 days in its example); use the `expires_in`
  value from the response and refresh when under a day remains or on a 401. Refresh
  tokens last about a month, so an account unused for a month must sign in again.
- Calls (from memory; verify): `GET https://api.myanimelist.net/v2/users/@me`;
  `GET /v2/users/@me/animelist?fields=list_status&limit=1000&nsfw=true` (paged through
  `paging.next`); `PUT /v2/anime/{id}/my_list_status` (form fields `status`, `score`,
  `num_watched_episodes`, `start_date`, `finish_date`, `num_times_rewatched`,
  `is_rewatching`; every field is optional, one that is left out stays, and the answer is
  the entry as it is afterwards); `GET /v2/anime/{id}?fields=my_list_status` for one entry;
  `DELETE /v2/anime/{id}/my_list_status`. A list does not carry `num_times_rewatched`
  unasked, so the count of a listed entry is unknown and a push leaves it alone.
- `media_id` is the MAL ID, which AniList supplies as `idMal`. A show without `idMal`
  cannot be synced to MAL and is listed under "Not on MyAnimeList".
- **Client ID risk and fallback.** MAL's agreement says the client ID must not be shared
  with third parties, the API must not be used with anything that infringes intellectual
  property, and the ID can be revoked at any time. Therefore:
  - The MAL client ID is not committed to the repository; it is injected at build time.
  - Settings → Trackers → MyAnimeList has an advanced field "Use my own client ID", with
    a link to MAL's API page. When filled, it replaces the built-in ID
    (`tracker_accounts.client_id`).
  - A 401 or 403 whose body names an invalid client marks the built-in ID as revoked:
    MAL sync pauses, the settings page explains why and points at the own-ID field, and
    everything else keeps working.
  - A build without a MAL client ID hides the built-in sign-in and offers only the
    own-ID path.

**Kitsu** (from memory; verify every line)

- API base `https://kitsu.app/api/edge` (formerly `kitsu.io`), JSON:API format
  (`application/vnd.api+json`).
- Sign-in uses the OAuth2 **password grant**:
  `POST https://kitsu.app/api/oauth/token` with `grant_type=password`, `username` (email)
  and `password`. So Moonreel shows an email and password form for Kitsu. The password is
  sent once over HTTPS and never stored; only the returned access and refresh tokens are
  kept. The form says this in one line.
- Refresh: `grant_type=refresh_token`.
- Calls: `GET /users?filter[self]=true`; list with
  `GET /library-entries?filter[userId]=<id>&filter[kind]=anime&include=anime,anime.mappings&page[limit]=500`;
  create with `POST /library-entries`; update with `PATCH /library-entries/<entry id>`
  (attributes `status`, `progress`, `ratingTwenty`, `startedAt`, `finishedAt`,
  `reconsumeCount`, `reconsuming`); delete with `DELETE /library-entries/<entry id>`.
- `media_id` is Kitsu's own anime ID. Resolve it from AniList or MAL IDs with
  `GET /mappings?filter[externalSite]=anilist/anime&filter[externalId]=<AniList id>&include=item`
  (or `myanimelist/anime` with the MAL ID). Cache the result in `shows.kitsu_id`. A show
  with no mapping is listed under "Not on Kitsu".

### Client identifiers

| Service | Identifier | Confidential? | Where it comes from |
|---|---|---|---|
| AniList | Client ID | No. It is visible in the sign-in URL every user opens | Committed in `crates/trackers/identifiers.toml`; overridable at build time with `MOONREEL_ANILIST_CLIENT_ID` |
| MyAnimeList | Client ID | Yes, by MAL's agreement | Build-time only: `MOONREEL_MAL_CLIENT_ID`, a CI secret. Never committed |
| Kitsu | Whatever spike S12 finds is required | Unknown | Decided with S12 |

- A build without an identifier for a service hides that service's built-in sign-in. This
  is the normal state of MyAnimeList in source builds, including the AUR source package.
- AniList and MyAnimeList both offer an advanced field "Use my own client ID"
  (`trackers.anilist_client_id`, `trackers.mal_client_id`), with the redirect URI the
  user must register shown beside it. A filled field replaces the built-in identifier.
- The maintainer registers the built-in clients before the one-click sign-in is built
  ([16](16-roadmap.md#stage-d-accounts)).

### Sign-in flow in the app

1. `trackers_begin_login(tracker)` returns `{ kind: "browser", url, state }` or
   `{ kind: "form", fields }` (Kitsu).
2. For browser flows the host opens the URL in the default browser and stores the pending
   `state` (and PKCE verifier) in memory for 10 minutes. The verifier never reaches the
   page.
3. The browser redirects to `moonreel://auth/<tracker>…`. The OS starts Moonreel with the
   URL; the single-instance plugin hands it to the running app. Any program can open such
   a link, so an answer is taken only for the sign-in that waits: the page passes on only
   an answer that names a `state`, and `trackers_finish_login` compares it with the one
   that was sent, in constant time. A match uses the pending sign-in up. Anything else is
   `tracker.auth_state_mismatch`: another `state`, no pending sign-in, or one older than
   10 minutes. A token or code typed in by hand names no `state` and is taken while a
   sign-in waits.
4. On success: tokens go to the keychain, the account row is written, and the first sync
   starts.

Deep links are registered by the package (a `.desktop` file with
`x-scheme-handler/moonreel`). The AppImage registers at first run. Where registration fails, the paste-token fallback (AniList) or own-ID
instructions apply; MAL has no paste fallback, so its settings page shows the manual
step of copying the `code` parameter from the browser's address bar into a field.

### Sync

Trackers mirror `library_entries`: status, progress, score, dates, rewatch count.
Per-episode positions never leave the machine.

**When**

| Trigger | Action |
|---|---|
| A library entry changes locally | Queue a push for each connected tracker, delayed 10 s so rapid changes collapse |
| App start, every 30 minutes (`trackers.pull_interval_min`), "Sync now" | Pull the full list from each tracker, then run the push queue |
| Just after sign-in | First sync (below) |

Failed pushes retry after 1 min, 5 min, 30 min, 2 h, then daily for 7 days, then stay in
the queue marked failed until "Sync now".

**The push after watching** is what exists of the first row until the queue is built. It
runs when `trackers.push_on_watch` is on, and it is a sync of one show that only ever
pushes:

1. Nothing is asked of the tracker when the entry here has not changed since the link was
   written, or equals what the link holds. A saved position ends here.
2. Otherwise the entry is read from the tracker. Where its progress is higher than here,
   nothing is sent: the next full sync brings it in.
3. The table below decides. "Push local" is sent. "Merge" is sent when the status and
   progress here are the merged ones, and then without the score, which the next full
   sync settles. Everything else waits for the full sync, and so does an entry that is
   gone from the tracker.

**MyAnimeList's IDs.** Everything is keyed by the AniList ID, and MyAnimeList's list knows
only its own. Before the table is applied, each of its entries gets its AniList ID: from
the link, else from `shows.mal_id`, else from AniList, asked in one request for up to 50
IDs (`Page { media(idMal_in: $ids, type: ANIME) }`) through the catalog and its limiter.
An entry AniList has no show for, or flags as adult, is counted in the report of the sync
as unmatched and left as it is; so are all that had to be asked when AniList cannot be
reached, until the next sync.

**First sync after connecting.** A summary dialog shows: entries only in Moonreel, only
on the tracker, in both and equal, in both and different. One button, "Merge", applies:

- Only local → created on the tracker.
- Only remote → created locally (show data is fetched in the background; episodes 1 to
  `progress` are marked watched without history events).
- Different → the higher progress wins with its status; ties keep local; a score present
  on one side only is kept; two different scores keep local.

A second button, "Not now", connects the account without syncing; sync can be started
later from settings. Nothing is deleted on either side during a first sync.

**Every later sync, per show and tracker.** Let `local_changed` mean
`library_entries.updated_at > tracker_links.synced_local_updated_at`, and
`remote_changed` mean the fetched status, progress or score differs from the values
stored in `tracker_links`.

| Local changed | Remote changed | Action |
|---|---|---|
| no | no | Nothing |
| yes | no | Push local |
| no | yes | Apply remote to local. If remote progress rose, mark the new episodes watched. If it fell, lower `progress` and clear the watched flag on integer episodes above it (positions are kept). |
| yes | yes | **Merge if safe**, else conflict |
| entry gone remotely, link exists | | Conflict of kind "removed on tracker". "Keep the tracker's" removes the show from the list here (what was watched stays), deletes the link, and marks the links of the other trackers `local_removed`, so that none of them brings it back. "Keep mine" creates the entry again |
| link has `local_removed = 1`, no entry here | any | Nothing: the user removed the show here and kept it on the tracker |
| link has `local_removed = 1`, entry here | any | The show was added again: as "no link", and what is written then clears the mark |
| no link, entry exists remotely | | Create locally |
| no link, entry exists locally | | Create remotely |

A merge is safe when both sides agree after taking the higher progress, and no score is
overwritten: progress = max of both; status = the side with the higher progress (equal
progress and different status is not safe); score = whichever side has one (two different
scores is not safe). A score is sent only while `trackers.sync_scores` is on; otherwise
no request names it. The count of rewatches only rises: the higher of the two is written
to the side that has the lower, and a count the tracker did not tell is left alone.
Anything else writes a `sync_conflicts` row (both versions as JSON;
a remote entry that no longer exists is stored as `null`), emits
`moonreel://trackers/conflict`, and waits. The conflict dialog shows both versions side
by side with "Keep mine" and "Keep <tracker>'s". Unresolved conflicts block sync for that
show on that tracker only.

Applying a remote change updates the local entry and therefore counts as a local change
for the **other** trackers, which is how an edit made on AniList's website reaches
MyAnimeList and Kitsu. It cannot loop: after each push the link stores what was pushed,
so the next pull sees no remote change.

**Deleting.** Removing a show from the watchlist deletes remotely only when the user
ticks "Also remove from connected trackers" in the confirmation. Otherwise each tracker
link for the show is marked `local_removed`
([07](07-data-and-storage.md#rules-the-schema-cannot-express)), and sync leaves that show
alone on that tracker until the user adds it to the watchlist again. Adding it again
clears the mark and the next sync treats it as "exists on both sides". The confirmation
says which will happen: "It stays on AniList and will not come back here unless you add
it again."

A show that was never synced gets a link that carries only the mark, since the tracker
may list it all the same. A deletion that fails leaves the mark instead, so the show
stays away here; until the queue exists it is not tried again. `library_remove` takes the
choice as `also_on_trackers`. The confirmation does not offer the box yet, and sends
`false`.

### Tracker errors

| Code | Cause | Behaviour |
|---|---|---|
| `tracker.auth_expired` | 401, or refresh failed | Account shows "Sign in again"; queue is kept |
| `tracker.auth_state_mismatch` | The answer to a sign-in names another `state`, or no sign-in waits for it | The answer is ignored; a sign-in that waits keeps waiting |
| `tracker.client_revoked` | MAL rejects the client ID | Sync pauses for MAL; own-ID guidance shown |
| `tracker.rate_limited` | 429 | Wait as told, continue |
| `tracker.network` | No connection, timeout, 5xx | Retry with the schedule above |
| `tracker.not_on_service` | No media ID on that tracker | Listed in the tracker's "not synced" list; not retried |
| `tracker.rejected` | 4xx on a write | Logged with the response body; entry marked failed; surfaced in sync status |

## Terms Moonreel must respect

| Service | Rule | How Moonreel complies |
|---|---|---|
| AniList | Free for non-commercial use | Moonreel is free ([D2](17-decisions.md)) |
| AniList | No hoarding or mass collection | Only what the user views is fetched and cached, with the lifetimes in [07](07-data-and-storage.md#caches-and-their-limits) |
| AniList | No use in competing list or tracker services | Moonreel is a client that syncs to AniList; it runs no list service of its own |
| AniList | Apps with "AniList" in their name must say "unofficial" or "for AniList" | The name is Moonreel; UI text says "Sign in with AniList" |
| MyAnimeList | Client ID confidential; revocable; not with infringing use | Build-time injection, own-ID fallback, graceful loss of MAL sync |
| MyAnimeList | Their marks only for attribution | Plain text "MyAnimeList", no logo in the app icon or name |
| AniSkip | Community service | Cached, optional, never required for playback |

This reading of these terms is not legal advice; see
[13-legal-and-distribution.md](13-legal-and-distribution.md).
