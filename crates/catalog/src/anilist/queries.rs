// SPDX-License-Identifier: GPL-3.0-or-later

//! The queries of docs/08-metadata-and-trackers.md, What is fetched. Anything a user typed
//! or a source named goes in as a variable, never into the text of a query.

use std::sync::LazyLock;

/// The most AniList gives on one page.
pub const PAGE: usize = 50;
/// The most it gives of what belongs to a studio or a person.
pub const WORKS: usize = 25;
/// Title searches combined into one request.
pub const TITLES_AT_ONCE: usize = 10;
pub const TRENDING_COUNT: usize = 20;
/// How many shows any other row holds.
pub const ROW_COUNT: usize = 20;

const SHOW_FIELDS: &str = "id idMal title { romaji english native } synonyms format status \
    episodes duration season seasonYear averageScore genres \
    coverImage { large extraLarge color } nextAiringEpisode { episode airingAt } isAdult \
    description(asHtml: false) bannerImage trailer { id site }";

/// The show page asks for every studio, which one query cannot do beside this.
static LIST_FIELDS: LazyLock<String> = LazyLock::new(|| {
    format!("{SHOW_FIELDS} studios(isMain: true) {{ edges {{ isMain node {{ id name }} }} }}")
});

const DETAIL_FIELDS: &str = "startDate { year month day } endDate { year month day } \
    source popularity favourites hashtag \
    studios { edges { isMain node { id name } } } \
    tags { name rank isMediaSpoiler isGeneralSpoiler } \
    characters(page: 1, perPage: 12, sort: [ROLE, RELEVANCE]) { \
      edges { \
        role \
        node { id name { full } image { medium } } \
        voiceActors(language: JAPANESE, sort: RELEVANCE) \
          { id name { full } languageV2 image { medium } } \
      } \
    } \
    staff(page: 1, perPage: 6, sort: RELEVANCE) { \
      edges { role node { id name { full } image { medium } } } \
    } \
    recommendations(page: 1, perPage: 12, sort: RATING_DESC) { \
      nodes { \
        rating \
        mediaRecommendation { id title { romaji english } format episodes averageScore \
          coverImage { large color } isAdult } \
      } \
    } \
    streamingEpisodes { title } \
    relations { edges { relationType node { id type format isAdult title { romaji english } \
      coverImage { large color } } } } \
    rankings { rank type format year season allTime } \
    stats { scoreDistribution { score amount } statusDistribution { status amount } } \
    externalLinks { site url type language isDisabled } \
    reviews(page: 1, perPage: 5, sort: RATING_DESC) { \
      nodes { id summary score rating ratingAmount private user { name } } \
    }";

/// Next to nothing, to learn whether AniList can be reached.
pub const CHECK: &str = "query { GenreCollection }";

/// One show by its ID, with what the show page needs. No adult filter: it would lose the
/// answer, so the flag is read instead.
pub fn detail() -> String {
    format!(
        "query ($id: Int) {{ Media(id: $id, type: ANIME) {{ {SHOW_FIELDS} {DETAIL_FIELDS} }} }}"
    )
}

/// Up to [`PAGE`] shows by their IDs.
pub fn by_ids() -> String {
    format!(
        "query ($ids: [Int]) {{ Page(perPage: {PAGE}) \
         {{ media(id_in: $ids, type: ANIME) {{ {} }} }} }}",
        *LIST_FIELDS
    )
}

/// Up to [`PAGE`] shows by their MyAnimeList IDs.
pub fn by_mal_ids() -> String {
    format!(
        "query ($ids: [Int]) {{ Page(perPage: {PAGE}) \
         {{ media(idMal_in: $ids, type: ANIME) {{ {} }} }} }}",
        *LIST_FIELDS
    )
}

/// `count` title searches in one request: `$t0` and on, answered as `q0` and on.
pub fn by_titles(count: usize) -> String {
    let variables: Vec<_> = (0..count).map(|at| format!("$t{at}: String")).collect();
    let pages: Vec<_> = (0..count)
        .map(|at| {
            format!(
                "q{at}: Page(perPage: 8) \
                 {{ media(search: $t{at}, type: ANIME, isAdult: false) {{ {} }} }}",
                *LIST_FIELDS
            )
        })
        .collect();
    format!("query ({}) {{ {} }}", variables.join(", "), pages.join(" "))
}

/// Shows, studios and people under the same words, `count` of each.
pub fn search(count: usize) -> String {
    format!(
        "query ($text: String) {{ \
         shows: Page(perPage: {count}) \
         {{ media(search: $text, type: ANIME, isAdult: false) {{ {} }} }} \
         studios: Page(perPage: {count}) \
         {{ studios(search: $text, sort: SEARCH_MATCH) {{ id name }} }} \
         people: Page(perPage: {count}) \
         {{ staff(search: $text, sort: SEARCH_MATCH) \
         {{ id name {{ full }} image {{ medium }} }} }} }}",
        *LIST_FIELDS
    )
}

/// Several named lists in one request. Each part brings the variables it names.
pub fn combined(parts: &[(String, String)]) -> String {
    let declared: Vec<&str> = parts
        .iter()
        .map(|(declared, _)| declared.as_str())
        .filter(|declared| !declared.is_empty())
        .collect();
    let lists: Vec<&str> = parts.iter().map(|(_, list)| list.as_str()).collect();
    // A pair of brackets around nothing is an error.
    let declared = if declared.is_empty() {
        String::new()
    } else {
        format!("({}) ", declared.join(", "))
    };
    format!("query {declared}{{ {} }}", lists.join(" "))
}

/// The shows of one filter and order, under the name `alias`.
pub fn listed(alias: &str, count: usize, filter: &str, sort: &str) -> String {
    format!(
        "{alias}: Page(perPage: {count}) {{ media(type: ANIME, {filter}sort: {sort}, \
         isAdult: false) {{ {} }} }}",
        *LIST_FIELDS
    )
}

/// What AniList's users recommend beside one show. As a page, since a show that AniList does
/// not have would otherwise fail the whole request.
pub fn recommended(alias: &str) -> String {
    format!(
        "{alias}: Page(perPage: 1) {{ media(id: ${alias}, type: ANIME) {{ \
         recommendations(page: 1, perPage: {ROW_COUNT}, sort: RATING_DESC) {{ nodes {{ \
         mediaRecommendation {{ type {} }} }} }} }} }}",
        *LIST_FIELDS
    )
}

/// The same beside a few shows. Fewer beside each: the good ones come more than once.
pub fn recommended_beside(alias: &str, shows: usize) -> String {
    format!(
        "{alias}: Page(perPage: {shows}) {{ media(id_in: ${alias}, type: ANIME) {{ \
         recommendations(page: 1, perPage: 8, sort: RATING_DESC) {{ nodes {{ \
         rating mediaRecommendation {{ type {} }} }} }} }} }}",
        *LIST_FIELDS
    )
}

pub fn related(alias: &str) -> String {
    format!(
        "{alias}: Page(perPage: {PAGE}) {{ media(id_in: ${alias}, type: ANIME) {{ id \
         relations {{ edges {{ relationType node {{ type {} }} }} }} }} }}",
        *LIST_FIELDS
    )
}

/// What of `${alias}` airs between two times, neither of them included.
pub fn airing_of(alias: &str) -> String {
    format!(
        "{alias}: Page(perPage: {PAGE}) {{ airingSchedules(airingAt_greater: ${alias}From, \
         airingAt_lesser: ${alias}To, mediaId_in: ${alias}, sort: TIME) \
         {{ episode airingAt media {{ {} }} }} }}",
        *LIST_FIELDS
    )
}

/// One page of all that airs between two times, neither of them included. The schedule takes no
/// adult filter, so the flag is read.
pub fn schedule() -> String {
    format!(
        "query ($from: Int, $to: Int, $page: Int) {{ Page(page: $page, perPage: {PAGE}) {{ \
         pageInfo {{ hasNextPage }} \
         airingSchedules(airingAt_greater: $from, airingAt_lesser: $to, sort: TIME) \
         {{ episode airingAt media {{ {} }} }} }} }}",
        *LIST_FIELDS
    )
}

/// One page of a filtered list, `filters` being each the name of an argument with its type.
/// Only those that are set are in it: AniList finds nothing for a filter that is `null`.
pub fn discover(filters: &[(&str, &str)]) -> String {
    let declared: Vec<_> = filters
        .iter()
        .map(|(name, kind)| format!(", ${name}: {kind}"))
        .collect();
    let given: Vec<_> = filters
        .iter()
        .map(|(name, _)| format!(", {name}: ${name}"))
        .collect();
    format!(
        "query ($page: Int, $perPage: Int, $sort: [MediaSort]{}) {{ \
         Page(page: $page, perPage: $perPage) {{ \
         pageInfo {{ currentPage hasNextPage total }} \
         media(type: ANIME, isAdult: false, sort: $sort{}) {{ {} }} }} }}",
        declared.concat(),
        given.concat(),
        *LIST_FIELDS
    )
}

/// The genres and tags a filtered list can be asked by.
pub const FILTERS: &str = "query { GenreCollection \
    MediaTagCollection { name category description isAdult } }";

/// One page of a studio's shows. With `filtered`, also what only a filter reads.
pub fn studio(filtered: bool) -> String {
    let more = if filtered {
        "source countryOfOrigin startDate { year month day } \
         tags { name rank isMediaSpoiler isGeneralSpoiler }"
    } else {
        ""
    };
    format!(
        "query ($id: Int, $page: Int, $sort: [MediaSort]) {{ Studio(id: $id) {{ \
         id name isAnimationStudio media(sort: $sort, page: $page, perPage: {WORKS}) {{ \
         pageInfo {{ currentPage hasNextPage total }} nodes {{ type {} {more} }} }} }} }}",
        *LIST_FIELDS
    )
}

/// One page of what a person voiced, and one of what they worked on.
pub fn staff() -> String {
    format!(
        "query ($id: Int, $page: Int, $sort: [MediaSort]) {{ Staff(id: $id) {{ \
         id name {{ full native }} image {{ large }} description(asHtml: false) \
         primaryOccupations \
         characterMedia(sort: $sort, page: $page, perPage: {WORKS}) {{ pageInfo {{ hasNextPage }} \
         edges {{ characterRole characters {{ id name {{ full }} image {{ medium }} }} \
         node {{ type {0} }} }} }} \
         staffMedia(sort: $sort, type: ANIME, page: $page, perPage: {WORKS}) {{ \
         pageInfo {{ hasNextPage }} edges {{ staffRole node {{ type {0} }} }} }} }} }}",
        *LIST_FIELDS
    )
}

/// One page of the shows a character is in, each with who voices it there.
pub fn character() -> String {
    format!(
        "query ($id: Int, $page: Int, $sort: [MediaSort]) {{ Character(id: $id) {{ \
         id name {{ full native }} image {{ large }} description(asHtml: false) \
         media(sort: $sort, type: ANIME, page: $page, perPage: {WORKS}) {{ \
         pageInfo {{ hasNextPage }} edges {{ characterRole \
         voiceActors(sort: RELEVANCE) {{ id name {{ full }} languageV2 image {{ medium }} }} \
         node {{ type {} }} }} }} }} }}",
        *LIST_FIELDS
    )
}

/// The characters of the show page, with their voices in every language.
pub const CAST: &str = "query ($id: Int) { Media(id: $id, type: ANIME) { isAdult \
    characters(page: 1, perPage: 12, sort: [ROLE, RELEVANCE]) { edges { role \
    node { id name { full } image { medium } } \
    voiceActors(sort: RELEVANCE) { id name { full } languageV2 image { medium } } } } } }";
