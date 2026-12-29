// SPDX-License-Identifier: GPL-3.0-or-later

//! The queries of docs/08-metadata-and-trackers.md, What is fetched. Anything a user typed
//! or a source named goes in as a variable, never into the text of a query.

/// The most AniList gives on one page.
pub const PAGE: usize = 50;
/// Title searches combined into one request.
pub const TITLES_AT_ONCE: usize = 10;
pub const TRENDING_COUNT: usize = 20;

const LIST_FIELDS: &str = "id idMal title { romaji english native } synonyms format status \
    episodes duration season seasonYear averageScore genres \
    coverImage { large extraLarge color } nextAiringEpisode { episode airingAt } isAdult";

const DETAIL_FIELDS: &str = "description(asHtml: false) bannerImage \
    startDate { year month day } endDate { year month day } \
    source popularity favourites hashtag \
    trailer { id site } \
    studios { edges { isMain node { name } } } \
    tags { name rank isMediaSpoiler isGeneralSpoiler } \
    characters(page: 1, perPage: 12, sort: [ROLE, RELEVANCE]) { \
      edges { \
        role \
        node { name { full } image { medium } } \
        voiceActors(language: JAPANESE, sort: RELEVANCE) { name { full } languageV2 image { medium } } \
      } \
    } \
    staff(page: 1, perPage: 6, sort: RELEVANCE) { \
      edges { role node { name { full } image { medium } } } \
    } \
    recommendations(page: 1, perPage: 12, sort: RATING_DESC) { \
      nodes { \
        rating \
        mediaRecommendation { id title { romaji english } format episodes averageScore coverImage { large color } isAdult } \
      } \
    } \
    streamingEpisodes { title } \
    relations { edges { relationType node { id type format isAdult title { romaji english } } } }";

/// Next to nothing, to learn whether AniList can be reached.
pub const CHECK: &str = "query { GenreCollection }";

/// One show by its ID, with what the show page needs. No adult filter: it would lose the
/// answer, so the flag is read instead.
pub fn detail() -> String {
    format!(
        "query ($id: Int) {{ Media(id: $id, type: ANIME) {{ {LIST_FIELDS} {DETAIL_FIELDS} }} }}"
    )
}

/// Up to [`PAGE`] shows by their IDs.
pub fn by_ids() -> String {
    format!(
        "query ($ids: [Int]) {{ Page(perPage: {PAGE}) \
         {{ media(id_in: $ids, type: ANIME) {{ {LIST_FIELDS} }} }} }}"
    )
}

/// Up to [`PAGE`] shows by their MyAnimeList IDs.
pub fn by_mal_ids() -> String {
    format!(
        "query ($ids: [Int]) {{ Page(perPage: {PAGE}) \
         {{ media(idMal_in: $ids, type: ANIME) {{ {LIST_FIELDS} }} }} }}"
    )
}

/// `count` title searches in one request: `$t0` and on, answered as `q0` and on.
pub fn by_titles(count: usize) -> String {
    let variables: Vec<_> = (0..count).map(|at| format!("$t{at}: String")).collect();
    let pages: Vec<_> = (0..count)
        .map(|at| {
            format!(
                "q{at}: Page(perPage: 8) \
                 {{ media(search: $t{at}, type: ANIME, isAdult: false) {{ {LIST_FIELDS} }} }}"
            )
        })
        .collect();
    format!("query ({}) {{ {} }}", variables.join(", "), pages.join(" "))
}

/// The lists of Home, only those asked for. `season` takes `$season` and `$year`.
pub fn home(trending: bool, season: bool) -> String {
    let mut pages = Vec::new();
    if trending {
        pages.push(format!(
            "trending: Page(perPage: {TRENDING_COUNT}) \
             {{ media(type: ANIME, sort: TRENDING_DESC, isAdult: false) {{ {LIST_FIELDS} }} }}"
        ));
    }
    if season {
        pages.push(format!(
            "season: Page(perPage: {PAGE}) {{ media(type: ANIME, season: $season, \
             seasonYear: $year, sort: POPULARITY_DESC, isAdult: false) {{ {LIST_FIELDS} }} }}"
        ));
    }
    // A declared variable that nothing uses is an error.
    let variables = if season {
        "($season: MediaSeason, $year: Int) "
    } else {
        ""
    };
    format!("query {variables}{{ {} }}", pages.join(" "))
}

/// Miruro-style filtered catalog discovery. Callers must omit unset variables rather than
/// sending explicit `null`, which causes AniList to return zero results when `search` is set.
pub fn discover() -> String {
    format!(
        "query ($page: Int, $perPage: Int, $search: String, $genre: String, \
         $season: MediaSeason, $seasonYear: Int, $format: MediaFormat, \
         $status: MediaStatus, $sort: [MediaSort]) {{ \
           Page(page: $page, perPage: $perPage) {{ \
             pageInfo {{ currentPage hasNextPage total }} \
             media(type: ANIME, isAdult: false, search: $search, genre: $genre, \
                   season: $season, seasonYear: $seasonYear, format: $format, \
                   status: $status, sort: $sort) {{ {LIST_FIELDS} bannerImage }} \
           }} \
         }}"
    )
}
