# 8. Metadata and trackers

Moonreel talks to four services about shows. All requests come from Rust, through one
HTTP client that refuses every host outside its list
([13](13-legal-and-distribution.md#privacy)) and sends the user agent
`Moonreel/<version>`. The setting `network.proxy` applies to all of them; empty means the
proxy variables of the environment.

| Service | Used for | Account needed | Status of the facts below |
|---|---|---|---|
| AniList | Catalog (covers, show data, trending, season, airing, search), and tracker | Only for tracking | Terms, rate limit and sign-in flows read from AniList's docs repository on 2026-12-25 |
| AniSkip | Intro, outro and recap times | No | Endpoints read from its OpenAPI file on 2026-12-25 |
| MyAnimeList | Tracker | Yes | Sign-in details read from MAL's authorisation page and API agreement on 2026-12-25; list endpoints from memory |
| Kitsu | Titles, synopses and air dates of episodes | No | **From memory**; Kitsu's docs could not be fetched ([appendix B](appendix-b-open-spikes.md)) |

No sign-in and no sync was run against a real account. What this document says of the
services' answers is what the code expects of them.

## AniList as the catalog

Endpoint: `POST https://graphql.anilist.co` with a JSON body `{query, variables}`.
Public data needs no token, and the catalog sends none.

### Rate limit

AniList's documented limit is 90 requests per minute, but its docs currently state a
degraded limit of **30 per minute**. Responses carry `X-RateLimit-Limit` and
`X-RateLimit-Remaining`; a 429 carries `Retry-After` and `X-RateLimit-Reset`. Clients that
ignore 429s may be blocked.

The limiter for AniList:

- One request every 3 s (**20 per minute**), burst 5.
- If a response shows `X-RateLimit-Remaining` ≤ 3, all requests stop for 60 s.
- On 429: all requests stop for `Retry-After` seconds (60 when the header is
  missing, at most an hour), then the request is sent once more. A second 429 is
  `catalog.rate_limited` with the parameter `seconds`, and the page asks again when the
  wait is over.
- Requests triggered by what the user is looking at go ahead of background ones.
- There is no other retry: a failed connection, a 5xx or an answer that cannot be read
  fails at once.
- A request times out after 15 s. A request otherwise waits out a stop, with two
  exceptions that give up: a search after 10 s, and the title lookup of "Wrong
  show?" after 5 s.

The catalog and the AniList tracker share it (`crates/common`, [G97](17-decisions.md)):
AniList counts their requests together. The tracker's requests are background ones, except
those of a sign-in. MyAnimeList has a limiter of its own with one request a second: its
documentation names no limit.

A tracker's request that is answered with a 429 waits as long as it was told to and goes
out again, so a sync goes on where it stopped. One that is refused three times has failed.

Title searches and the rows of Home are combined into one request with GraphQL aliases.
AniList may count each alias as a request of its own (seen once,
[S21](appendix-b-open-spikes.md#s21-small-api-facts)), so aliases save round trips and
perhaps no budget.

### What is fetched

Every listing and every search for shows includes `isAdult: false` in its filter
([G9](17-decisions.md)). Lookups by ID cannot be filtered that way without losing the
answer, so they read the `isAdult` flag instead: nothing AniList says of an adult-flagged
entry is stored, and a watchlist import that points at one is dropped from what is shown.
IDs that are flagged, or that AniList does not know, are remembered for 24 h in memory and
not asked about again.

A row that was stored before AniList flagged its show is removed, and its pictures with it.
A row that holds the ID and the flag takes its place, so that My List and its counts, Home
and History leave the show out, also when the library names it only later (an entry, a mark
or a sitting). Where the library names it already, the row keeps its name too. Nothing of
the user's is deleted, and an export still holds the show. The show comes back when AniList
answers about it without the flag. A flagged row that nothing of the user's refers to goes
after 90 days, as other rows do. Of a show's relations and recommendations, only anime that
are not flagged are kept.

**List fields:** `id idMal title{romaji english native} synonyms format status episodes
duration season seasonYear averageScore genres coverImage{large extraLarge color}
nextAiringEpisode{episode airingAt} isAdult description(asHtml:false) bannerImage
trailer{id site} studios(isMain:true){edges{isMain node{id name}}}`. Of the description the
first 300 characters are kept, cut between two words ([G88](17-decisions.md)).

**Fields of the show page**, on top of those, with the whole description and all studios:
`startDate{year month day} endDate{…} source popularity favourites hashtag
tags{name rank isMediaSpoiler isGeneralSpoiler} characters(perPage: 12){edges{role node{id
name{full} image{medium}} voiceActors(language: JAPANESE){id name{full} languageV2
image{medium}}}} staff(perPage: 6){edges{role node{id name{full} image{medium}}}}
recommendations(perPage: 12, sort: RATING_DESC){nodes{rating mediaRecommendation{…}}}
streamingEpisodes{title} relations{edges{relationType node{id type format isAdult
title{romaji english} coverImage{large color}}}} rankings{rank type format year season
allTime} stats{scoreDistribution{score amount} statusDistribution{status amount}}
externalLinks{site url type language isDisabled} reviews(perPage: 5, sort:
RATING_DESC){nodes{id summary score rating ratingAmount private user{name}}}`.

The fields and arguments of every query were checked against AniList's documented schema on
2026-12-30. None of the queries that came that day has been sent to AniList yet.

The queries:

| Need | Query | Asked when |
|---|---|---|
| Show page | `Media(id: $id, type: ANIME) { …all fields }` | The show page is opened and its row is out of date; "Wrong show?" needs the title of the new entry; the local matcher follows a sequel ([04](04-local-library.md#4-match)) |
| Shows by AniList ID | `Page(perPage: 50) { media(id_in: $ids, type: ANIME) {…} }` | In the background, for shows the watchlist, a position or the history names that AniList has not described |
| Shows by MyAnimeList ID | `Page(perPage: 50) { media(idMal_in: $ids, type: ANIME) {…} }` | In the background, when a sync meets a MyAnimeList entry whose AniList ID is not known |
| Title searches | `Page(perPage: 8) { media(search: $title, type: ANIME, isAdult: false) {…} }`, up to 10 aliased per request | `catalog_search_metadata` (one title); the local matcher (ten titles) |
| Search from anywhere | `shows: Page(perPage: 6) {media(search: $text, type: ANIME, isAdult: false) {…}} studios: Page(perPage: 6) {studios(search: $text, …) {id name}} people: Page(perPage: 6) {staff(search: $text, …) {id name{full} image{medium}}}`, in one request | `catalog_search` |
| Rows of Home | One aliased `Page` for each row, up to six per request ([Rows](#rows)) | Home is opened, for the rows that are out of date |
| Filtered list | `Page(page: $page, perPage: 50) { pageInfo{currentPage hasNextPage total} media(type: ANIME, isAdult: false, sort:, …) {…} }`, with an argument for each filter that is set ([Filters](#filters)) | `catalog_discover` |
| What can be filtered by | `GenreCollection MediaTagCollection{name category description isAdult}`, without what is for adults | `catalog_filters` |
| Schedule | `Page(page: $page, perPage: 50) { pageInfo{hasNextPage} airingSchedules(airingAt_greater:, airingAt_lesser:, sort: TIME) {episode airingAt media{…}} }`, page by page, at most eight. It takes no adult filter, so the flag is read | `catalog_schedule` |
| A studio | `Studio(id: $id) { id name isAnimationStudio media(sort:, page:, perPage: 25) {…} }` | `catalog_studio`; `catalog_discover` with a studio |
| A person | `Staff(id: $id) { id name{full native} image description primaryOccupations characterMedia(…){edges{characterRole characters{…} node{…}}} staffMedia(…){edges{staffRole node{…}}} }`, 25 of each on a page | `catalog_staff` |
| A character | `Character(id: $id) { id name{full native} image description media(…){edges{characterRole voiceActors{…} node{…}}} }`, 25 on a page | `catalog_character` |
| Voices in every language | `Media(id: $id, type: ANIME) { isAdult characters(perPage: 12){edges{role node{…} voiceActors{…}}} }` | `catalog_cast` |
| Reachability | `GenreCollection`: only whether an answer comes is used | "Retry" of the offline banner (`catalog_check_connection`) |

- One `Page` holds at most 50 entries, so a longer list of IDs is split over several
  requests.
- Season: winter is January–March, spring April–June, summer July–September, fall
  October–December, from the user's local date.
- Descriptions come as text with occasional HTML tags and "(Source: …)" lines: tags are
  stripped, `<br>` becomes a newline, and the result is shown as plain text only. The
  source line itself stays: it credits the text. The description of a person or a character
  is in AniList's own markup: what that marks as a spoiler is left out, and of a link the
  words stay.
- An external link is kept only when AniList does not call it disabled and it begins with
  `http://` or `https://`. A private review is left out.
- Of the tags at most 18 are kept, and of a character's voice actors the first.
- `streamingEpisodes` gives episode titles where a title starts with `Episode N` and a
  separator.

### Rows

A row has a name, and `catalog_rows` answers any number of them at once, each with its shows,
when it was fetched and whether it is out of date. With `refresh`, AniList is asked first for
the ones that are out of date, together. With `background` that request lets every other go
first: it is meant for rows that are not in view yet.

| Name | Shows | From | Out of date after |
|---|---|---|---|
| `continue` | Continue watching | This computer | Never: worked out each time, like the seven below |
| `up_next` | On the Watching list, not in `continue`, with the next episode on disk | This computer | |
| `new_on_disk` | With the file that was added last first, 20 | This computer | |
| `collection:<name>` | That collection of the user's, the one added last first | This computer | |
| `ready_to_start` | Planned, nothing watched, and on disk | This computer | |
| `rewatch` | Completed and not watched for 90 days, the best scored first, 20 | This computer | |
| `favourites`, `favourites_on_disk` | The favourite shows of the AniList account, all or those on disk | This computer | |
| `suggested` | What MyAnimeList suggests to its account, of what is on no list ([below](#the-myanimelist-account)) | This computer | |
| `trending`, `top10` | `sort: TRENDING_DESC`, 20; the first ten of these | AniList | 1 h |
| `season` | `season:`, `seasonYear:`, `sort: POPULARITY_DESC`, 50 | AniList | 6 h, or a new season |
| `upcoming` | The same of the next season, 20 | AniList | 6 h, or a new season |
| `popular` | `sort: POPULARITY_DESC`, 20 | AniList | 6 h |
| `genre:<name>` | `genre:`, `sort: TRENDING_DESC`, 20 | AniList | 6 h |
| `because:<AniList ID>` | `recommendations` of that show, 20, without those on a list other than Planning | AniList | 6 h |
| `recommended` | `recommendations` of the finished shows with the highest scores (the best eight), without those on a list. Home has it only with an AniList account | AniList | 6 h, or other shows with the highest scores |
| `airing_today` | `airingSchedules` of the user's day for the shows on Watching and Planning (`mediaId_in`) | AniList | 1 h, a new day, or another show on these lists |
| `franchise_next` | The sequels (`relations`, `SEQUEL`) of the 50 completed shows changed last, that are out and on no list other than Planning | AniList | 6 h, or another completed show |

- Every show comes as a card: what AniList says, the files there are, the list it is on, the
  episode to go on with, and the airing the card is about.
- `airing_today` and `franchise_next` ask nothing while the lists they are about are empty.
- `catalog_taste` says which shows `because:` can be of (the two an episode was watched of
  last), which genres `genre:` can be of (the three watched most), and which collections have a
  show, and which trackers have an account.

### Filters

`catalog_discover` leaves out every filter that is not set. AniList's own bounds are not part
of a range, so each is sent one further out than the user chose.

| Filter | AniList's argument |
|---|---|
| Search text | `search` |
| Genres, tags, without tags | `genre_in`, `tag_in`, `tag_not_in` |
| Season and its year; years from and to | `season`, `seasonYear`; `startDate_greater`, `startDate_lesser` |
| Formats, statuses, sources, country | `format_in`, `status_in`, `source_in`, `countryOfOrigin` |
| Score, episodes, minutes, each from and to | `averageScore_…`, `episodes_…`, `duration_…` with `greater` and `lesser` |
| On this computer; on one of the user's lists, or on none | `id_in`, `id_not_in`. Where no show is left, AniList is not asked |
| Studio | None: `media` has no such argument. The pages of the studio's shows are fetched, and the other filters are applied to them in the host, so a page may hold fewer shows, or none, and say that another follows |

- The sort is `popularity`, `score`, `newest` or `title`; without one it is the best match
  for a search text and trending otherwise.
- The words for genres, seasons, formats, statuses and sources go to AniList as the page
  gives them.
- Whether several genres or tags have to be there all together is AniList's to say, and has
  not been tried. With a studio, all of them have to be.

### Commands

| Command | Gives | Asks the network |
|---|---|---|
| `catalog_rows` | The named [rows](#rows) | Only with `refresh`, and only for rows that are out of date |
| `catalog_taste` | Which shows and genres rows can be of | Never |
| `catalog_discover` | One page of a filtered list, with the page number, whether another follows and the total | Once an hour for the same filters |
| `catalog_filters` | The genres and tags | Once in 7 days |
| `catalog_schedule` | What airs from one time until before another, at most a week, by time | Once an hour for the same times |
| `catalog_studio`, `catalog_staff`, `catalog_character` | One page about it, by popularity or the newest first, with its shows | Once in 7 days for each page |
| `catalog_cast` | The characters of a show with their voices in every language | Once in 7 days |
| `catalog_search` | Up to six shows, studios and people for a text; nothing when a later search began before it was answered. One that was not sent by then is not sent | Always |
| `catalog_search_own` | Up to six shows on disk and six others on a list, by any title they have, those that begin with the words first | Never |
| `catalog_search_metadata` | Up to eight shows for a title, best first | Always |
| `catalog_show` | The show: its data from AniList, its episodes with positions and marks, its watchlist entry, when it was fetched and whether it is out of date | Only with `refresh`, and only when out of date |
| `catalog_episode_metadata` | Titles, synopses and air dates of a show's episodes | Kitsu, when nothing is stored or it is older than 7 days |
| `catalog_open_link` | Nothing; the page that AniList names for the show opens in the browser | Never |
| `catalog_rematch` | Nothing ([Wrong show?](#wrong-show)) | AniList, for a title, at most 5 s |
| `catalog_check_connection` | Nothing; the result arrives as the connection event | Always |

### Freshness

The cache answers first. `catalog_show` returns what is stored, with
when it was fetched and whether it is out of date
([07](07-data-and-storage.md#caches-and-their-limits)). The page then asks again with
`refresh`, which asks AniList only for what is out of date. A show is out of date when it
has no row, when its row has list fields only, or when the row is older than its
lifetime. A list answer never makes a show page look fresh.

`catalog_rows` works the same way. The other answers that are kept (the filtered list, the
filters, the schedule, studios and people) are asked for by the command itself once they are
out of date. When AniList cannot be reached, the old answer is given, and the schedule says
that it is old.

### Images

`coverImage.extraLarge` is fetched, and `large` only for a show without one. `color` is the
placeholder background while loading. Images are fetched by Rust, cached, made narrower, and
served to the page through `moonreel-img://` ([03](03-architecture.md#images)).

| Route | Serves |
|---|---|
| `cover/<id>/<width>` | The show's cover |
| `banner/<id>/<width>` | The show's banner |
| `anilist-asset/<path>` | A picture of a character, a member of staff or a recommended show, from `s4.anilist.co` |
| `episode-thumb/<file id>/<width>` | One frame of a local video file, cut by `ffmpeg` where it is installed |

A picture is downloaded once, within 30 s, and kept only when it is at most 8 MiB and its
content is JPEG, PNG, GIF, WebP or AVIF. A picture that fails is a 404 to the page, which
shows the placeholder; the next visit tries again.

### When AniList is unreachable

- Cached shows, the rows of Home as they are stored, the watchlist, the history and the
  local library render from the database.
- A search needs AniList and fails with `catalog.network`. So does a filtered list, a
  schedule, a studio or a person that was never fetched; one that was is shown as it was.
- Nothing blocks playback.
- The host tells the page with `moonreel://app/connection` and
  `{service: "anilist", online}`. The state follows the catalog's own requests: any HTTP
  answer, an error status included, is online; a request that could not be sent is
  offline. It starts as online, and requests to other services do not change it.

## Kitsu: titles of episodes

AniList has no synopsis and no air date for an episode. `catalog_episode_metadata` gets
them from Kitsu, without an account:

1. `GET https://kitsu.app/api/edge/mappings?filter[externalSite]=anilist/anime&filter[externalId]=<AniList ID>&include=item`
   finds Kitsu's ID of the show. It is used at once and not stored.
2. `GET https://kitsu.app/api/edge/anime/<id>/episodes?sort=number&page[limit]=20&page[offset]=<n>`,
   for at most five pages, so for at most 100 episodes.

Of each episode the number, `canonicalTitle`, `synopsis` (else `description`) and
`airdate` are kept, in `episode_metadata`, for 7 days. Each request has 12 s. When Kitsu
cannot be reached or has no mapping, or when one of the pages fails, the stored rows are
returned, however old, or an empty list. Nothing records that Kitsu had no answer, so such a show is asked about again
at every call. Kitsu is not a tracker here.

## Titles

`ui.title_language` chooses the title a show is listed under: English, romaji or native.
Where the chosen one is missing the order is romaji, English, native. A show AniList has
not described yet has the one title its stub holds. A show's data always carries all
three titles.

## Airing and notifications

- AniList's `nextAiringEpisode` is stored as `next_airing_episode` and `next_airing_at`.
  The show page names the next airing only for a `RELEASING` show whose time lies ahead.
- Whether an episode is out, whether a Continue watching card is "new", and which airing
  a waiting show names are worked out from those two columns
  ([07](07-data-and-storage.md#rules-the-schema-cannot-express)). An air time is found by
  counting back one week per episode, so it needs a show that is still airing.
- **Keeping them fresh.** Once an hour a task asks AniList, in the background, about the
  shows on the Watching list that air or are still to: those whose named airing is over an
  hour past, and those it was not asked about for 6 hours. The hour leaves the notification
  below its time.
- **Notifications in the app.** The bell lists what happened while nobody looked, whatever the
  settings say. The host stores each in `notifications` once: an episode of a show on the Watching list
  that has aired, by the same check as below; new files after a scan, one line for each show, or one in
  all where they are of more than five shows (the first files of a library are no news); a conflict of
  the sync; a sign-in that a tracker takes no longer, or that ends within 14 days; a new version of Moonreel that was not skipped.
  The last four go again when they are settled. Rows go after 90 days, and the oldest where there
  are more than 200. Only codes and numbers are stored: the page has the words.
- **Desktop notification.** With `notifications.new_episodes` on (default off), a task
  checks every 15 minutes, from the moment the first-run notice is accepted. For each show
  with status `watching` whose stored `next_airing_at` has passed by no more than a day, it
  shows one notification and writes a row to `notified_episodes`, so that it is shown once.
  It uses stored data only and asks AniList nothing itself. The text names the show by its English title, else romaji.
- The same setting switches the notification about new local files after a scan
  ([04](04-local-library.md#when-a-scan-runs)).

## Which show a file is

Local folders are matched to AniList entries by `crates/library`: title searches, a
score from 0 to 1, and the tiers `matched`, `needs_review` and `unmatched`. The rules, and
the match by hand (`local_group_match`), are in [04](04-local-library.md#4-match). A match
by hand changes the group and its files; it moves no position, sitting or watchlist entry.

### Wrong show?

`catalog_rematch(from, to)` gives the local groups and files of one AniList ID to another
entry, as a match by hand that no scan changes ([04](04-local-library.md#4-match)). Every folder
matched to the show goes: one of several is matched alone in "Unmatched" only. The same entry
again settles a guess.

What was recorded under the ID stays there, unless it came with an address from version 0.1:
then positions, marks, sittings, the watchlist entry and tracker
links go along ([07](07-data-and-storage.md#rules-the-schema-cannot-express),
[G56](17-decisions.md), [G57](17-decisions.md)). Before it moves anything it asks AniList
about the new entry, unless what is stored is younger than a day, and waits at most 5 s:
completion is judged by the new show's episodes. The player is told the new ID, and
`moonreel://library/changed` is emitted for both shows.

A show needs a folder in the library, or an address from version 0.1 (its row in
`source_refs`, which nothing writes any more except the move itself,
[07](07-data-and-storage.md#leftovers-of-version-01)). For one with neither there is nothing to
give away: `rematchable` is false, the dialog ([02](02-screens-and-flows.md#wrong-show)) offers no
other entry, and the command answers `engine.result_shifted`.

Also left from version 0.1: the fields `source_title`, `moves_along` and `needs_check` of
`catalog_show`'s answer, which are empty or false for every show added since.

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
  `interval.endTime`, `skipType` and `episodeLength`
  ([S21](appendix-b-open-spikes.md#s21-small-api-facts)). A "not found" answer and any
  HTTP error are both treated as "no segments", but an error is not cached. A segment is
  kept when its start is not negative and its end lies after its start.
- `episodeLength` is 0 when a session starts, because the length is not known yet. When the
  file's duration is known and a returned `episodeLength` is more than 5 s off, Moonreel asks
  once more with that duration, in whole seconds, and uses the answer if it is not empty. It
  asks once for each length in a run. A request that failed does not count.
- With `playback.skip_times` off nothing is asked.
- Timeout 5 s. Fetched when a session starts, in parallel with loading; never delays
  playback.
- Cached in `skip_times` ([07](07-data-and-storage.md#caches-and-their-limits)). An answer
  for length 0 is stored also when it is empty; an answer for a given length only when it
  is not.
- How segments are used: [05](05-player.md#skip-segments-aniskip).
- Moonreel does not submit or vote on skip times.

## Trackers

Two trackers are built: AniList and MyAnimeList. Each mirrors the watchlist of
[07](07-data-and-storage.md#what-was-watched-and-the-lists) with every field an entry has there
([What a sync compares](#what-a-sync-compares)). What is missing is listed under
[Not built yet](#not-built-yet).

### The interface

```rust
#[async_trait]
pub trait Tracker: Send + Sync {
    fn id(&self) -> TrackerKind;                     // Anilist | Mal
    /// `loopback` is the address at which the host waits for the browser, if it does.
    fn begin_login(&self, client: Client<'_>, loopback: Option<&str>) -> LoginStart;
    async fn finish_login(&self, credential: &str, login: &LoginDetails)
        -> Result<TrackerAccount, TrackerError>;
    async fn fetch_list(&self, account: &TrackerAccount) -> Result<RemoteList, TrackerError>;
    async fn fetch_changes(&self, account: &TrackerAccount, since: i64)
        -> Result<RemoteList, TrackerError>;            // changed at `since` or later
    async fn fetch_entry(&self, account: &TrackerAccount, media_id: &str)
        -> Result<Option<RemoteEntry>, TrackerError>;
    async fn upsert(&self, account: &TrackerAccount, media_id: &str, patch: &EntryPatch)
        -> Result<RemoteEntry, TrackerError>;
    async fn delete(&self, account: &TrackerAccount, media_id: &str, entry_id: Option<&str>)
        -> Result<(), TrackerError>;
    async fn add_custom_lists(&self, account: &TrackerAccount, names: &[String])
        -> Result<Vec<String>, TrackerError>;        // the names of all there are then
    async fn delete_custom_list(&self, account: &TrackerAccount, name: &str)
        -> Result<(), TrackerError>;
}

pub struct RemoteList {
    pub entries: Vec<RemoteEntry>,
    pub options: Option<ListOptions>,                // the score format and the custom lists
}

pub struct RemoteEntry {
    pub media_id: String, pub entry_id: Option<String>,
    pub anilist_id: Option<AnilistId>, pub mal_id: Option<MalId>,
    pub status: LibraryStatus, pub progress: u32, pub score: Option<u8>,   // score on Moonreel's 0-100 scale
    pub details: EntryDetails,                       // None in a field: the service did not say
    pub updated_at: Option<i64>,
}

pub enum Change<T> { Keep, Set(T) }

pub struct EntryPatch {
    pub status: LibraryStatus, pub progress: u32,
    pub score: Change<Option<u8>>,                   // Set(None) takes the score away
    pub details: EntryDetails,                       // None in a field: left out of the request
}

/// Dates and notes: an empty text is none.
pub struct EntryDetails {
    pub started_on: Option<String>, pub finished_on: Option<String>, pub rewatches: Option<u32>,
    pub notes: Option<String>, pub private: Option<bool>,
    pub hidden_from_status_lists: Option<bool>, pub priority: Option<u32>,
    pub tags: Option<Vec<String>>, pub collections: Option<Vec<String>>,
    pub advanced_scores: Option<BTreeMap<String, f64>>,                    // only read
}
```

A field of a patch that is `Keep` or None is left out of the request, and the service keeps what
it has. No client fills such a field with a zero or an empty value. `upsert` answers with
the entry as the service holds it afterwards, not with what was sent; where
MyAnimeList's answer cannot be read, the entry is taken to be what was sent.

| Command | Arguments | Gives |
|---|---|---|
| `trackers_status` | | The accounts: `tracker`, `username`, `user_id`, `client_id`, `status`, `last_synced_at`, `signed_in_until`, `created_at`, `score_format` |
| `trackers_queue` | | For each account: `tracker`, `running`, the `error` that ended the last sync, how many shows are `waiting`, and the `failed` ones, each with its `show`, `error` and `retry_at` |
| `trackers_clients` | | For each tracker: whether a client is `built_in`, and the `redirects` to register for one of the user's own |
| `trackers_begin_login` | `tracker` | `{tracker, authorize_url, paste_url}`. `paste_url` ends at a page that shows the token, and is null where there is none |
| `trackers_finish_login` | `tracker`, `pasted` | The account. `pasted` is a token, a code or the whole address the browser ended at |
| `trackers_compare` | `tracker` | What a first sync would find: `{only_here, only_there, equal, different, unmatched}`. It changes nothing |
| `trackers_missing` | `tracker` | The shows of the lists that have no entry on this tracker: it does not know them, or they were not sent yet |
| `trackers_disconnect` | `tracker` | Nothing |
| `trackers_sync_now` | `tracker` | `{tracker, pulled, pushed, merged, conflicts, unmatched}` |
| `trackers_retry` | `tracker` | Nothing. The shows that failed are tried again at once |
| `trackers_conflicts_list` | | The conflicts, newest first |
| `trackers_conflict_resolve` | `conflict_id`, `choice`: `local` or `remote` | Nothing |

An account has one of three statuses:

| Status | Set when |
|---|---|
| `connected` | A sign-in succeeded; a sync ran to its end |
| `needs_auth` | A request found no stored token, or the service answered 401. The page says "Sign in again to resume syncing" |
| `client_revoked` | MyAnimeList answered 401 or 403 and named the client. The page opens the client-ID field |

Only a `connected` account is synced by itself, and only after its
[first sync](#the-first-sync). "Sync now" runs for any account, and sets
it to `connected` when it succeeds.

### Status and score mapping

| Moonreel | AniList | MyAnimeList |
|---|---|---|
| `watching` | `CURRENT` | `watching` |
| `rewatching` | `REPEATING` | `watching` with `is_rewatching` |
| `planning` | `PLANNING` | `plan_to_watch` |
| `completed` | `COMPLETED` | `completed` |
| `paused` | `PAUSED` | `on_hold` |
| `dropped` | `DROPPED` | `dropped` |

A status Moonreel does not know is read as `planning`. Any status with `is_rewatching` is read as
`rewatching`, since MyAnimeList also sets it beside `completed`.

Moonreel stores a score from 0 to 100, or none.

| | AniList | MyAnimeList |
|---|---|---|
| Written as | `scoreRaw`, the value; none as 0 | `score` from 0 to 10, the value divided by ten and rounded half up; none as 0 |
| Read as | `score(format: POINT_100)`; 0 is none | The value times ten; 0 is none |
| Written in the app as | The format of the account: out of 100, out of 10 with a decimal, out of 10, one to five stars, or three faces | Out of 10 |
| Two scores are the same when | They are equal | They are equal as MyAnimeList would store them |

Scores are shown and set in the format of the connected account, of `trackers.primary` where there
are two, and in half points out of 10 without one. A star is 10, 30, 50, 70 or 90 and a face 35, 60
or 85; another value is shown as the nearest. **These values are from memory** of how AniList
stores them.

### Service details

#### AniList

- `POST https://graphql.anilist.co` with `Authorization: Bearer <token>`.
- Who: `Viewer { id name avatar { large } options { titleLanguage } unreadNotificationCount
  mediaListOptions { scoreFormat animeList { customLists } } }`. It is asked for with every list too.
- List: `MediaListCollection(userId:, type: ANIME) { lists { entries { id mediaId status
  progress score(format: POINT_100) repeat startedAt completedAt notes private
  hiddenFromStatusLists priority customLists advancedScores updatedAt media { idMal } } } }`, in one
  request. An entry on several custom lists is read once per list; the last one read
  stays.
- Changes: `Page(perPage: 50) { mediaList(userId:, type: ANIME, sort: UPDATED_TIME_DESC) }`
  with the same fields, page by page until an entry is older than the last one known.
  AniList has no filter by time.
- One entry: `MediaList(userId:, mediaId:, type: ANIME)` with the same fields. "Not
  found" is no entry.
- Write: `SaveMediaListEntry(mediaId:, status:, progress:, scoreRaw:, repeat:, startedAt:,
  completedAt:, notes:, private:, hiddenFromStatusLists:, priority:, customLists:)`. Status and
  progress are always sent, the rest only when it is to change. A date without a year is null in
  all its parts.
- Custom lists: `UpdateUser(animeListOptions: { customLists: })`, which replaces all names, and
  `DeleteCustomList(customList:, type: ANIME)`.
- Delete: `DeleteMediaListEntry(id:)`, which needs the entry's own ID.
- The media ID is the AniList ID. The token lasts a year and has no refresh: a 401 ends the
  sign-in. When it ends is read from the token itself (a JWT, `exp`) and kept in
  `tracker_accounts.signed_in_until`. From 14 days before, the bell says so and the page
  offers to sign in anew.

#### MyAnimeList

- `https://api.myanimelist.net/v2` with `Authorization: Bearer <token>`.
- Who: `GET /users/@me`.
- List: `GET /users/@me/animelist?fields=list_status&limit=1000&nsfw=true`, following
  `paging.next` for at most 50 pages. Read: `node.id` and, of `list_status`, `status`,
  `score`, `num_episodes_watched`, `is_rewatching`, `updated_at`, and what has to be asked for by
  name: `start_date`, `finish_date`, `num_times_rewatched`, `priority`, `tags`, `comments`.
- Changes: the same with `limit=100&sort=list_updated_at`, which gives the newest first,
  until an entry is older than the last one known.
- One entry: `GET /anime/<id>?fields=my_list_status`. A 404 is no entry.
- Write: `PUT /anime/<id>/my_list_status` as a form. `status`, `is_rewatching`
  and `num_watched_episodes` are always sent; `score`, `num_times_rewatched`, `comments`,
  `priority`, `tags` (with commas), `start_date` and `finish_date` only when they are to change.
  MyAnimeList's reference does not name the two dates as fields of a write. If they are ignored,
  its answer lacks them and the dates here stay.
- Delete: `DELETE /anime/<id>/my_list_status`. A 404 counts as done.
- The media ID is the MyAnimeList ID, which AniList gives as `idMal`. A show without one
  is passed over without a word when it would be pushed.
- A MyAnimeList entry finds its AniList ID through a link that names it, else through
  `shows.mal_id`, else by asking AniList (`idMal_in`, through the catalog and its limiter).
  An entry that finds none is counted as `unmatched` and left as it is; the page says how
  many there were.
- Before a request, the access token is renewed (`grant_type=refresh_token`) when less than a
  day of it is left, or less than a tenth where it lasts under ten days. A 401 renews it once
  and asks again. A refresh token works once, so only one renewal runs at a time.

### Client identifiers

Both services need a client ID. No client secret is used.

- **Of the user.** The settings `trackers.anilist_client_id` and `trackers.mal_client_id`
  ([09](09-settings.md)), which "Use my own client ID" on Settings → Trackers writes. One that
  is set is the one used.
- **Built in.** AniList's two IDs are constants in `crates/trackers/src/identifiers.rs`: they
  stand in the address of every sign-in, so they are no secret. One is registered with the
  redirect `moonreel://auth/anilist`, the other with AniList's own page that shows the token
  (`https://anilist.co/api/v2/oauth/pin`). MyAnimeList wants its ID kept confidential, so it is
  in no file: a build takes it from `MOONREEL_MAL_CLIENT_ID`, which the release workflow fills
  from a secret of the repository ([11](11-platforms-and-packaging.md#build)).
- **Today neither is registered**, so nothing is built in, and the page opens the field for an
  ID of the user's own at once. Without any ID `trackers_begin_login` fails with
  `tracker.rejected`.

A user who registers a client enters the redirect addresses the page lists:
`moonreel://auth/anilist` for AniList, and for MyAnimeList both
`http://127.0.0.1:24873/callback` and `moonreel://auth/mal`. The ID a sign-in used is kept in
`tracker_accounts.client_id`. Client IDs, tokens and verifiers are hidden in the log.

### Sign-in flow in the app

"Sign in with …" is one button on Settings → Trackers. Where a client is built in, the
first-run setup offers it too.

1. The page calls `trackers_begin_login`. The host makes a random `state` (and, for
   MyAnimeList, a PKCE verifier) and keeps both in memory for ten minutes; neither crosses IPC
   but in the address to open. A new sign-in for the same tracker replaces the one that waits.
   For MyAnimeList the host also listens at `127.0.0.1:24873`.
2. The page opens the address in the browser with `app_open_external`, and waits.
3. The user allows access there. The service then sends the browser back:
   - **AniList** to `moonreel://auth/anilist`. The system hands the link to Moonreel, as an
     argument of a start: the instance that runs gets it from the second start, and a first
     start reads its own ([11](11-platforms-and-packaging.md#desktop-files-and-links)).
   - **MyAnimeList** to the address the host listens at. The listener is bound to this computer,
     answers only a request that names the `state`, with a small page that says the window can be
     closed, and stops with the first right answer or after ten minutes. If the port is taken,
     the sign-in uses `moonreel://auth/mal` instead.
4. The host finishes the sign-in itself. A link has to name the `state` of the sign-in that
   waits, compared in constant time: any program can open such a link. One that does not is
   `tracker.auth_state_mismatch` and the sign-in goes on waiting. A link that says the user
   refused is `tracker.auth_cancelled` and ends it.
5. The host asks the service who the user is, stores the tokens
   ([07](07-data-and-storage.md#secrets)) and writes the account. It tells the page with
   `moonreel://auth/callback`, `{tracker, error}`. No sync starts.

**By hand.** While a sign-in waits, the page offers to paste the answer: for AniList "Copy a
token instead" opens the page that shows one, where a client for it is built in; for MyAnimeList
the address the browser ended at. After two minutes without an answer the page says that nothing
has come back. `trackers_finish_login` takes what was pasted. It may leave out the `state`, since
no other program typed it, but one it names must be right.

A sign-in waits in memory only: a link that arrives after Moonreel was closed belongs to none.

| | AniList | MyAnimeList |
|---|---|---|
| Grant | Implicit | Authorization code with PKCE, method `plain` |
| Address | `https://anilist.co/api/v2/oauth/authorize?client_id=…&response_type=token&state=…` | `https://myanimelist.net/v1/oauth2/authorize?response_type=code&client_id=…&state=…&code_challenge=…&code_challenge_method=plain&redirect_uri=…` |
| Comes back | `access_token` and `state` in the fragment | `code` and `state` in the query |
| Exchange | None | `POST https://myanimelist.net/v1/oauth2/token` with `grant_type=authorization_code`, `client_id`, `code`, `code_verifier`, `redirect_uri` |
| Stored | The access token and when it ends | Access token, refresh token, when the access token ends and how long it lasts |

`trackers_disconnect` ends a sync that runs and deletes the tokens, the account, its links,
its conflicts and what waits for it. It asks the service nothing, so the client stays allowed there until the user revokes it.
Signing in again after a `needs_auth` keeps the links; signing in as another user does not.

### The first sync

After a sign-in nothing is read or written until the user has seen what a sync would do.
Settings → Trackers compares the two lists (`trackers_compare`) and shows how many shows are
only here, only there, the same and different, and how many entries have no show on AniList.

- **"Merge the lists"** runs the sync below. Nothing is deleted on either side, since no show has
  a link yet: what one side lacks it gets, the higher progress counts, and what cannot be told is
  a conflict.
- **"Not now"** leaves both lists alone. The page keeps the offer.

Where the account shows titles in another language than Moonreel, the page offers to take that over.
Scores follow the account by themselves.

Until then the account has no `last_synced_at`: no sync runs by itself, and no change here is
queued for it.

### Sync

A sync brings the watchlist here and the list on one tracker in step. One service in the
host does it (`TrackerService` of `crates/trackers`, [G97](17-decisions.md)). For each
tracker it does one thing at a time: a sync by "Sync now", a sync by itself
([The periodic sync](#the-periodic-sync)), or the sending of single shows
([What waits](#what-waits)). A sign-in is stored, and a conflict settled, only when nothing
else runs. One tracker does not hold up the other.

1. **Pull.** "Sync now" reads the whole list. A sync by itself reads what was changed on the
   tracker since the last one, and the whole list when that was last read 24 hours ago or
   longer: only the whole list shows that an entry was deleted. How far the list was read is
   the tracker's own time of its newest change, so the clock here does not matter. It is not
   moved on when AniList could not be asked for the IDs of new entries: those are read again. A
   failure ends the sync; a 401 also sets the account's status.
2. **Read** every watchlist entry here. Flagged shows are not among them.
3. **Find the AniList ID** of every remote entry ([Service details](#service-details)).
4. **Decide** for each show that either side or a link names, by the table below. After a
   pull of the changes these are the shows it named and those that changed here; the entry of
   the latter is read first. The entry here and the link are read at that moment, so a show that
   was removed since the sync began stays away.
5. Store when the sync ran and set the account to `connected`. When anything changed
   here, `moonreel://library/changed` is emitted.

While it runs, `moonreel://trackers/sync` says so: `started`, `progress` with how many shows
are done, and `finished` with the report or the error. The page shows it on Settings →
Trackers and as a small mark on the button of the accounts in the top bar.

**The link** (`tracker_links`) holds what the tracker had when the show was last in
step, and the entry's `updated_at` here at that moment. From it:

- the entry here **changed** when its `updated_at` is later than the link's;
- a field of the remote entry **changed** when it differs from what the link says.

| Here | On the tracker | Link | Decision |
|---|---|---|---|
| None | None | Any | Nothing |
| None | Any | Marked as removed here | Nothing: the show stays away |
| Entry | None | None, or one marked as removed here | Push |
| None | Entry | None, or one not marked | Pull |
| Entry | None | Yes, not marked | Conflict `remote_deleted` |
| Entry | Entry | None, or one marked as removed here | Merge, else conflict `diverged` |
| Entry | Entry | Yes, not marked | Compared field by field, below. The answer is nothing, a push, a pull or a merge, else conflict `diverged` |

#### What a sync compares

Each field follows the side that changed it: changed only there, the value comes here; changed only
here, it goes there. A field the tracker has no place for stays here and is no difference.

| Field | AniList | MyAnimeList | Both changed it, or it was never compared |
|---|---|---|---|
| Status and progress, as one | `status`, `progress` | `status`, `is_rewatching`, `num_watched_episodes` | The side with the higher progress. Equal progress with two statuses is a conflict |
| Score, with `trackers.sync_scores` on | `scoreRaw` | `score` | That of the one side that has one. Two that differ are a conflict |
| Started, finished | `startedAt`, `completedAt` | `start_date`, `finish_date` | The first time the earlier day, later a conflict. A date known only in part is left alone |
| Rewatches | `repeat` | `num_times_rewatched` | The higher |
| Notes, with `trackers.sync_notes` on | `notes` | `comments` | The text that holds the other, else a conflict |
| Private, hidden from status lists | `private`, `hiddenFromStatusLists` | | Set, where either side has it |
| Priority, 0 to 2 | `priority`, of which more than 2 is read as 2 | `priority` | The higher |
| Tags | | `tags` | Those of both, without what one side took away |
| Collections | `customLists` | | The same |

With a setting off, the value here stays and is not sent. Notes are off by default, since they may
be private.

#### Custom lists

AniList's custom lists are the collections of My List. One that was made there appears here with
the next pull, and one that was deleted there goes here too. A collection made here is made there
once a show in it is sent. Deleting one that is also there deletes it there first; without a
connection nothing is deleted. After a disconnect all collections stay and belong to this computer
alone. MyAnimeList has none.

| Decision | On the tracker | Here |
|---|---|---|
| Push | The entry is written with the status and progress from here, and the other fields that differ | Nothing |
| Pull | Nothing | Episodes 1 to the remote progress are marked watched, without sittings, so the rules of [07](07-data-and-storage.md#rules-the-schema-cannot-express) run. A progress here that is higher is lowered to the remote one. Then the other fields that changed there are taken over |
| Merge | The merged entry is written, unless the tracker has it already | The answer is applied as a pull |
| Conflict | Nothing | Nothing. A row in `sync_conflicts` holds both sides |

- **A progress that fell on the tracker falls here too**, when nothing changed here: the
  watched marks of the episodes above it go. Where each episode was left stays, and so does
  the history. A show that is on no list here keeps its marks.
- A show that fails is put with [what waits](#what-waits) and the sync goes on. A 401, a
  third refusal with a 429, trouble with the database or the keychain, and three shows that
  fail in a row end it. Everything before that is kept.
- After a push, pull or merge the link is written anew.

**Conflicts** are listed on Settings → Trackers with the fields that differ, both sides and two buttons. A
conflict blocks nothing: the show is judged again at every sync that sees it, and its row
written anew. One whose two sides agree by then is gone. A new one is told by
`moonreel://trackers/conflict` and stands behind the bell
([Notifications](#airing-and-notifications)).

| Choice | What happens |
|---|---|
| "Keep mine" (`local`) | The entry from here is written to the tracker. A show the tracker does not have is `tracker.not_on_service` |
| "Keep AniList's" or "Keep MyAnimeList's" (`remote`), the entry is still there | It is applied as a pull |
| The same, the entry is gone from the tracker | The show is removed from the watchlist here; what was watched stays. On other trackers it is marked as removed here |

#### What waits

A change here goes out by itself. It is put into `sync_outbox`, one row for each show and
tracker, for every `connected` account that has had its first sync:

| Change | Queued |
|---|---|
| An episode was watched | With `trackers.push_on_watch` on (default) |
| A list, a score or watched marks changed by hand, for one show or many; an import | Always |
| A show removed with `also_on_trackers` | Always, as a deletion |

- Nothing is queued when the entry has nothing new for the tracker, as after a saved
  position, for a show the tracker does not know, and while a conflict of the show waits for
  the user.
- A row is held for **10 s**. A later change of the same show takes its place and begins the
  10 s anew, so that quick changes go out as one.
- Then the entry on the tracker is read and the table above decides, for this one show, as a
  sync would. The answer may also be a pull, a merge or a conflict.
- A failure is tried again after 1 min, 5 min, 30 min and 2 h, then daily for 7 days. After
  that the row stays and is marked as failed, until the next change of the show, a sync that
  gets it through, "Retry" or "Sync now".
- Where the tracker cannot be reached, the other rows whose time has come fail with the first
  one, without a request each. A sign-in that ended stops the sending and costs no row a try.
- The rows survive a restart. Settings → Trackers shows how many wait, and which shows failed,
  why, and when they are tried again.

#### The periodic sync

The first sync of a run comes 20 s after the first-run notice is accepted and the page has
drawn itself, the next ones every `trackers.pull_interval_min` minutes (default 30, from 15 to
240). A changed interval holds from the round after the current one. The time the computer
slept counts. A sync that fails is told on Settings → Trackers, and the next round comes
after the same wait.

#### Removing a show

`library_remove` removes the show here first. Then, for each tracker account:

- The link is marked as removed here, and a show without a link gets a link that is only that
  mark. A marked show is not pulled back. Adding the show again makes it an entry like any
  other, which a sync then merges or pushes.
- With `also_on_trackers` and a `connected` account, the deletion of the entry is queued
  ([What waits](#what-waits)). The link goes with it. A show that is back on a list by then is
  brought in step instead.

The page asks for it with a checkbox that begins empty.

### The AniList account

What an account holds beside its list (`crates/trackers/src/account.rs`). Without one no control of
these is there and nothing is asked.

| Command | Asks AniList for | Asked |
|---|---|---|
| `trackers_profile` | `Viewer { bannerImage createdAt siteUrl statistics { anime } }` | When the page opens, at most once an hour |
| `trackers_favourites` | Nothing: the copy in `favourites`. It is renewed by `Viewer { favourites }` | After a sync, after a sign-in and when the profile opens, at most once an hour |
| `trackers_set_favourite` | `isFavourite` of the thing, then `ToggleFavourite` if that is not what is wanted | On a press |
| `trackers_show` | `Page { mediaList(mediaId:, isFollowing: true) }`, and `userRating` of the show's recommendations | When the details or a card's menu under "More like this" open, at most once an hour |
| `trackers_recommend` | `SaveRecommendation(mediaId:, mediaRecommendationId:, rating:)` | On a press |
| `trackers_notifications` | `Page(perPage: 30) { notifications(resetNotificationCount: true, type_in:) }` | When the bell opens, and only then |
| `trackers_activity` | `Page(perPage: 25) { activities(isFollowing: true, type_in: [ANIME_LIST], sort: ID_DESC) }` | When its tab opens, and page by page as its end comes near. Not kept |
| `trackers_like` | `isLiked` of the activity, then `ToggleLikeV2(type: ACTIVITY)` if that is not what is wanted | On a press |
| `trackers_following` | `Page(perPage: 50) { following(userId:, sort: USERNAME) }` | As `trackers_activity` |

- **AniList's token has no scopes:** it can do whatever the account can. Beside the list, the three
  mutations above are all that is ever sent.
- AniList can only turn a favourite or a like round. What is known here may be old, so it is asked first how it
  stands there.
- The picture of the account and the number of unread notifications come with the lists that a sync
  reads anyway. Nothing is polled for them.
- What AniList marks as adult is left out here too, and `displayAdultContent` of the account is not
  read.
- All of it goes through the one [rate limit](#rate-limit).

### The MyAnimeList account

What it adds beside its list (`crates/trackers/src/mal_account.rs`). Its API has no favourites, no
notifications and nothing about other users, and Settings → Trackers says so. Nothing is sent but these
questions.

| Command | Asks MyAnimeList for | Asked |
|---|---|---|
| `trackers_mal_profile` | `GET /users/@me?fields=anime_statistics` | When the profile opens, at most once an hour |
| `trackers_mal_show` | `GET /anime/{id}?fields=mean,rank,popularity,num_list_users,num_scoring_users` | When the details of a show open whose MyAnimeList ID is known, at most once in 7 days |
| None: the row `suggested` | `GET /anime/suggestions?limit=50` | After a sync, after a sign-in and when the AniList profile opens, at most once in 6 hours |

- The suggestions come with MyAnimeList's IDs. Those that `shows` does not know are looked up at AniList
  in one go, and what AniList has no show for is left out.
- MyAnimeList leaves adult shows out of its suggestions, and what AniList marks as adult is left out
  here.

### Tracker errors

A failed command of this section answers with one of these
([10](10-errors-and-recovery.md#tracker)). None carries the tracker's name. A show that waits
keeps the code of its last failure.

| Code | Cause | What follows |
|---|---|---|
| `tracker.auth_expired` | No stored token; a 401; a sync for a tracker without an account | The account is `needs_auth` until the user signs in again |
| `tracker.auth_state_mismatch` | The answer to a sign-in names another `state`, or no sign-in waits for it | The answer is ignored; a sign-in that waits keeps waiting |
| `tracker.client_revoked` | MyAnimeList rejects the client ID | The account is `client_revoked` until a sign-in or a sync succeeds |
| `tracker.auth_cancelled` | The browser came back without a token or a code: the user refused | The sign-in is over |
| `tracker.rate_limited` | A 429. `seconds` is given where the service said how long; else it is 60 | The third refusal of one request. A sync ends, a show that was sent waits |
| `tracker.network` | No connection, a 5xx, an answer that cannot be read, a proxy that is not valid | A sync ends when the list cannot be read. A show that was sent waits |
| `tracker.not_on_service` | "Keep mine" for a show the tracker does not have | The conflict stays |
| `tracker.rejected` | Another 4xx; an error in AniList's answer; an empty token; **no client ID** | A show that was sent waits |

### Not built yet

What earlier versions of this document described and the code does not do. None of it
should be taken from an older text as a fact.

| Missing | Today |
|---|---|
| Registered clients | The code is there, the IDs are empty ([Client identifiers](#client-identifiers)). Every user enters an ID of their own |

Also missing:

- **Kitsu as a tracker.** There is no Kitsu sign-in and no Kitsu list.
- **The tracker's name in an error.** The texts of the `tracker.*` codes name
  `{tracker}`, and no code sends it.
- **A notice that tokens are kept in a file** where there is no keychain
  ([07](07-data-and-storage.md#secrets)).

## Terms Moonreel must respect

| Service | Rule | How Moonreel complies |
|---|---|---|
| AniList | Free for non-commercial use | Moonreel is free ([D2](17-decisions.md)) |
| AniList | No hoarding or mass collection | Only what the user views or keeps on a list is fetched and cached, with the lifetimes in [07](07-data-and-storage.md#caches-and-their-limits) |
| AniList | No use in competing list or tracker services | Moonreel is a client that syncs to AniList; it runs no list service of its own |
| AniList | Apps with "AniList" in their name must say "unofficial" or "for AniList" | The name is Moonreel; UI text says "Sign in with AniList" |
| MyAnimeList | Client ID confidential; revocable; not with infringing use | No ID is committed; each user can enter their own; a rejected ID stops MyAnimeList sync and nothing else |
| MyAnimeList | Their marks only for attribution | Plain text "MyAnimeList", no logo in the app icon or name |
| AniSkip | Community service | Cached, optional, never required for playback |

This reading of these terms is not legal advice; see
[13-legal-and-distribution.md](13-legal-and-distribution.md).
