// SPDX-License-Identifier: GPL-3.0-or-later

//! What AniList is asked about an account beside its list, and told of it
//! (docs/08-metadata-and-trackers.md, The AniList account). AniList knows no narrower permission
//! than all of the account, so nothing is sent but the two mutations below and the like of
//! `anilist_social`.

use moonreel_common::ids::AnilistId;
use moonreel_storage::{Favourite, FavouriteKind, LibraryStatus};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use crate::TrackerError;
use crate::anilist::AnilistTracker;
use crate::sync::from_anilist_status;

/// AniList gives no more of one kind at once, and nobody has more pages than these.
const FAVOURITE_PAGES: u32 = 20;

const PROFILE_QUERY: &str = "query {
  Viewer {
    name
    siteUrl
    bannerImage
    avatar { large }
    createdAt
    statistics {
      anime {
        count
        meanScore
        minutesWatched
        episodesWatched
        formats(sort: COUNT_DESC) { count meanScore minutesWatched format }
        statuses(sort: COUNT_DESC) { count meanScore minutesWatched status }
        scores { count meanScore minutesWatched score }
        lengths { count meanScore minutesWatched length }
        releaseYears(limit: 10, sort: COUNT_DESC) { count meanScore minutesWatched releaseYear }
        genres(limit: 10, sort: COUNT_DESC) { count meanScore minutesWatched genre }
        tags(limit: 10, sort: COUNT_DESC) { count meanScore minutesWatched tag { name isAdult } }
        studios(limit: 10, sort: COUNT_DESC) { count meanScore minutesWatched studio { id name } }
        voiceActors(limit: 10, sort: COUNT_DESC) {
          count meanScore minutesWatched voiceActor { id name { full } }
        }
        staff(limit: 10, sort: COUNT_DESC) {
          count meanScore minutesWatched staff { id name { full } }
        }
      }
    }
  }
}";

const FAVOURITES_QUERY: &str = "query ($page: Int) {
  Viewer {
    favourites {
      anime(page: $page, perPage: 25) {
        pageInfo { hasNextPage }
        nodes { id isAdult title { romaji } coverImage { medium } }
      }
      characters(page: $page, perPage: 25) {
        pageInfo { hasNextPage }
        nodes { id name { full } image { medium } }
      }
      staff(page: $page, perPage: 25) {
        pageInfo { hasNextPage }
        nodes { id name { full } image { medium } }
      }
      studios(page: $page, perPage: 25) {
        pageInfo { hasNextPage }
        nodes { id name }
      }
    }
  }
}";

const TOGGLE_FAVOURITE_MUTATION: &str = "mutation (
  $animeId: Int, $characterId: Int, $staffId: Int, $studioId: Int
) {
  ToggleFavourite(
    animeId: $animeId, characterId: $characterId, staffId: $staffId, studioId: $studioId
  ) {
    anime(page: 1, perPage: 1) { pageInfo { hasNextPage } }
  }
}";

const SHOW_QUERY: &str = "query ($id: Int!) {
  Media(id: $id, type: ANIME) {
    recommendations(page: 1, perPage: 25, sort: RATING_DESC) {
      nodes { userRating mediaRecommendation { id } }
    }
  }
  Page(page: 1, perPage: 25) {
    mediaList(mediaId: $id, type: ANIME, isFollowing: true, sort: UPDATED_TIME_DESC) {
      status
      progress
      score(format: POINT_100)
      user { name siteUrl avatar { medium } }
    }
  }
}";

const RECOMMEND_MUTATION: &str = "mutation (
  $mediaId: Int, $mediaRecommendationId: Int, $rating: RecommendationRating
) {
  SaveRecommendation(
    mediaId: $mediaId, mediaRecommendationId: $mediaRecommendationId, rating: $rating
  ) { userRating }
}";

// Reading them is what makes them read there.
const NOTIFICATIONS_QUERY: &str = "query {
  Page(page: 1, perPage: 30) {
    notifications(
      resetNotificationCount: true,
      type_in: [
        AIRING, RELATED_MEDIA_ADDITION, MEDIA_DATA_CHANGE, FOLLOWING, ACTIVITY_LIKE,
        ACTIVITY_REPLY_LIKE, THREAD_LIKE, THREAD_COMMENT_LIKE
      ]
    ) {
      __typename
      ... on AiringNotification { id createdAt episode media { ...show } }
      ... on RelatedMediaAdditionNotification { id createdAt media { ...show } }
      ... on MediaDataChangeNotification { id createdAt reason media { ...show } }
      ... on FollowingNotification { id createdAt user { ...person } }
      ... on ActivityLikeNotification { id createdAt user { ...person } activity { ...activity } }
      ... on ActivityReplyLikeNotification {
        id createdAt user { ...person } activity { ...activity }
      }
      ... on ThreadLikeNotification { id createdAt user { ...person } thread { siteUrl } }
      ... on ThreadCommentLikeNotification {
        id createdAt user { ...person } thread { siteUrl } comment { siteUrl }
      }
    }
  }
}
fragment show on Media { id isAdult title { romaji english native } }
fragment person on User { name siteUrl }
fragment activity on ActivityUnion {
  ... on TextActivity { siteUrl }
  ... on ListActivity { siteUrl }
  ... on MessageActivity { siteUrl }
}";

/// The account as AniList shows it, with its numbers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AnilistProfile {
    pub name: String,
    /// Its page there.
    pub page: Option<String>,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    #[ts(type = "number | null")]
    pub since: Option<i64>,
    pub shows: u32,
    pub episodes: u32,
    pub minutes: u32,
    /// Out of 100. 0 without a score.
    pub mean_score: f64,
    pub formats: Vec<ProfilePart>,
    pub statuses: Vec<ProfilePart>,
    pub scores: Vec<ProfilePart>,
    /// By the number of episodes.
    pub lengths: Vec<ProfilePart>,
    pub years: Vec<ProfilePart>,
    pub genres: Vec<ProfilePart>,
    pub tags: Vec<ProfilePart>,
    pub studios: Vec<ProfilePart>,
    pub voices: Vec<ProfilePart>,
    pub staff: Vec<ProfilePart>,
}

/// The shows that have something in common.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProfilePart {
    /// AniList's name of a format or a status, else a name to show.
    pub name: String,
    /// Of a studio or a person.
    pub id: Option<u32>,
    pub shows: u32,
    pub minutes: u32,
    pub mean_score: f64,
}

/// What an account has to do with one show.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ShowOnAnilist {
    /// What those say of it whom the user follows.
    pub following: Vec<FollowedEntry>,
    /// What the user said of the recommendations beside it.
    pub votes: Vec<RecommendationVote>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FollowedEntry {
    pub name: String,
    pub page: Option<String>,
    pub avatar_url: Option<String>,
    pub status: LibraryStatus,
    pub progress: u32,
    /// Out of 100.
    pub score: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RecommendationVote {
    pub anilist_id: AnilistId,
    pub vote: Vote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Vote {
    Up,
    Down,
    None,
}

impl Vote {
    fn rating(self) -> &'static str {
        match self {
            Self::Up => "RATE_UP",
            Self::Down => "RATE_DOWN",
            Self::None => "NO_RATING",
        }
    }
}

/// A notification that is kept by AniList.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AnilistNotice {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub created_at: i64,
    pub what: AnilistNews,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AnilistNews {
    Aired {
        show: NamedShow,
        episode: u32,
    },
    /// A show that belongs to one on the list was added.
    Related {
        show: NamedShow,
    },
    /// Something about a show on the list was put right. `reason` is in English.
    Changed {
        show: NamedShow,
        reason: Option<String>,
    },
    Followed {
        user: String,
        page: Option<String>,
    },
    /// Something the user wrote or did.
    Liked {
        user: String,
        page: Option<String>,
    },
}

/// A show that may not be known here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NamedShow {
    pub anilist_id: AnilistId,
    pub title_romaji: Option<String>,
    pub title_english: Option<String>,
    pub title_native: Option<String>,
}

#[derive(Deserialize)]
struct Titles {
    romaji: Option<String>,
    english: Option<String>,
    native: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Show {
    id: AnilistId,
    is_adult: Option<bool>,
    title: Option<Titles>,
}

impl Show {
    /// None of one that is not shown.
    pub(crate) fn named(self) -> Option<NamedShow> {
        if self.is_adult == Some(true) {
            return None;
        }
        let title = self.title;
        let (romaji, english, native) =
            title.map_or((None, None, None), |of| (of.romaji, of.english, of.native));
        Some(NamedShow {
            anilist_id: self.id,
            title_romaji: romaji,
            title_english: english,
            title_native: native,
        })
    }
}

/// A list that AniList leaves out where it is empty.
pub(crate) fn or_empty<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    from: D,
) -> Result<Vec<T>, D::Error> {
    let all: Option<Vec<Option<T>>> = Option::deserialize(from)?;
    Ok(all.into_iter().flatten().flatten().collect())
}

/// One row of the numbers, whatever it is about.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Part {
    count: u32,
    mean_score: f64,
    minutes_watched: u32,
    #[serde(flatten)]
    of: serde_json::Map<String, Value>,
}

impl Part {
    /// None of what has no name, or is not shown.
    fn into_profile(self) -> Option<ProfilePart> {
        let of = self.of.into_iter().next()?.1;
        if of["isAdult"] == json!(true) {
            return None;
        }
        let name = match &of {
            Value::Number(number) => Some(number.to_string()),
            Value::String(name) => Some(name.clone()),
            of => of["name"]
                .as_str()
                .or_else(|| of["name"]["full"].as_str())
                .map(Into::into),
        };
        Some(ProfilePart {
            name: name?,
            id: of["id"].as_u64().and_then(|id| id.try_into().ok()),
            shows: self.count,
            minutes: self.minutes_watched,
            mean_score: self.mean_score,
        })
    }
}

fn parts(all: Vec<Part>) -> Vec<ProfilePart> {
    all.into_iter().filter_map(Part::into_profile).collect()
}

#[derive(Deserialize)]
struct Viewed<T> {
    #[serde(rename = "Viewer")]
    viewer: T,
}

/// One kind of favourites, a page of it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Favourites {
    page_info: Option<PageInfo>,
    #[serde(deserialize_with = "or_empty")]
    nodes: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: Option<bool>,
}

/// None of what has no name, or is not shown.
fn favourite(kind: FavouriteKind, of: &Value) -> Option<Favourite> {
    if of["isAdult"] == json!(true) {
        return None;
    }
    let name = of["title"]["romaji"]
        .as_str()
        .or_else(|| of["name"]["full"].as_str())
        .or_else(|| of["name"].as_str())?;
    let image = of["coverImage"]["medium"]
        .as_str()
        .or_else(|| of["image"]["medium"].as_str());
    Some(Favourite {
        kind,
        id: of["id"].as_u64()?.try_into().ok()?,
        name: name.into(),
        image_url: image.map(Into::into),
    })
}

impl AnilistTracker {
    pub(crate) async fn profile(&self) -> Result<AnilistProfile, TrackerError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Viewer {
            name: String,
            site_url: Option<String>,
            banner_image: Option<String>,
            avatar: Option<Avatar>,
            created_at: Option<i64>,
            statistics: Statistics,
        }
        #[derive(Deserialize)]
        struct Avatar {
            large: Option<String>,
        }
        #[derive(Deserialize)]
        struct Statistics {
            anime: Anime,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Anime {
            count: u32,
            mean_score: f64,
            minutes_watched: u32,
            episodes_watched: u32,
            #[serde(deserialize_with = "or_empty")]
            formats: Vec<Part>,
            #[serde(deserialize_with = "or_empty")]
            statuses: Vec<Part>,
            #[serde(deserialize_with = "or_empty")]
            scores: Vec<Part>,
            #[serde(deserialize_with = "or_empty")]
            lengths: Vec<Part>,
            #[serde(deserialize_with = "or_empty")]
            release_years: Vec<Part>,
            #[serde(deserialize_with = "or_empty")]
            genres: Vec<Part>,
            #[serde(deserialize_with = "or_empty")]
            tags: Vec<Part>,
            #[serde(deserialize_with = "or_empty")]
            studios: Vec<Part>,
            #[serde(deserialize_with = "or_empty")]
            voice_actors: Vec<Part>,
            #[serde(deserialize_with = "or_empty")]
            staff: Vec<Part>,
        }

        let Viewed { viewer } = self
            .ask_now::<Viewed<Viewer>>(PROFILE_QUERY, json!({}))
            .await?;
        let anime = viewer.statistics.anime;
        Ok(AnilistProfile {
            name: viewer.name,
            page: viewer.site_url,
            avatar_url: viewer.avatar.and_then(|avatar| avatar.large),
            banner_url: viewer.banner_image,
            since: viewer.created_at,
            shows: anime.count,
            episodes: anime.episodes_watched,
            minutes: anime.minutes_watched,
            mean_score: anime.mean_score,
            formats: parts(anime.formats),
            statuses: parts(anime.statuses),
            scores: parts(anime.scores),
            lengths: parts(anime.lengths),
            years: parts(anime.release_years),
            genres: parts(anime.genres),
            tags: parts(anime.tags),
            studios: parts(anime.studios),
            voices: parts(anime.voice_actors),
            staff: parts(anime.staff),
        })
    }

    /// All of them, kind after kind. It takes a request for every 25 of the kind there are most
    /// of.
    pub(crate) async fn favourites(&self) -> Result<Vec<Favourite>, TrackerError> {
        #[derive(Deserialize)]
        struct Viewer {
            favourites: Option<All>,
        }
        #[derive(Deserialize)]
        struct All {
            anime: Option<Favourites>,
            characters: Option<Favourites>,
            staff: Option<Favourites>,
            studios: Option<Favourites>,
        }

        let mut found = Vec::new();
        for page in 1..=FAVOURITE_PAGES {
            let data: Viewed<Viewer> = self
                .ask_later(FAVOURITES_QUERY, json!({ "page": page }))
                .await?;
            let Some(all) = data.viewer.favourites else {
                break;
            };
            let mut more = false;
            for (kind, of) in [
                (FavouriteKind::Show, all.anime),
                (FavouriteKind::Character, all.characters),
                (FavouriteKind::Staff, all.staff),
                (FavouriteKind::Studio, all.studios),
            ] {
                let Some(of) = of else { continue };
                more |= of.page_info.and_then(|page| page.has_next_page) == Some(true);
                found.extend(of.nodes.iter().filter_map(|node| favourite(kind, node)));
            }
            if !more {
                break;
            }
        }
        Ok(found)
    }

    /// Whether it is a favourite there, and what it is called.
    pub(crate) async fn is_favourite(
        &self,
        kind: FavouriteKind,
        id: u32,
    ) -> Result<(bool, Favourite), TrackerError> {
        #[derive(Deserialize)]
        struct Data {
            item: Value,
        }
        let item = match kind {
            FavouriteKind::Show => {
                "Media(id: $id, type: ANIME) { id title { romaji } coverImage { medium } "
            }
            FavouriteKind::Character => "Character(id: $id) { id name { full } image { medium } ",
            FavouriteKind::Staff => "Staff(id: $id) { id name { full } image { medium } ",
            FavouriteKind::Studio => "Studio(id: $id) { id name ",
        };
        let query = format!("query ($id: Int!) {{ item: {item} isFavourite }} }}");
        let Data { item } = self.ask_now(&query, json!({ "id": id })).await?;
        let unnamed = || TrackerError::Rejected("AniList did not name the favourite".into());
        let one = favourite(kind, &item).ok_or_else(unnamed)?;
        Ok((item["isFavourite"] == json!(true), one))
    }

    /// AniList can only turn it round.
    pub(crate) async fn toggle_favourite(
        &self,
        kind: FavouriteKind,
        id: u32,
    ) -> Result<(), TrackerError> {
        let name = match kind {
            FavouriteKind::Show => "animeId",
            FavouriteKind::Character => "characterId",
            FavouriteKind::Staff => "staffId",
            FavouriteKind::Studio => "studioId",
        };
        let _: Value = self
            .ask_now(TOGGLE_FAVOURITE_MUTATION, json!({ name: id }))
            .await?;
        Ok(())
    }

    pub(crate) async fn of_show(&self, id: AnilistId) -> Result<ShowOnAnilist, TrackerError> {
        #[derive(Deserialize)]
        struct Data {
            #[serde(rename = "Media")]
            media: Option<Media>,
            #[serde(rename = "Page")]
            page: Option<Page>,
        }
        #[derive(Deserialize)]
        struct Media {
            recommendations: Option<Recommendations>,
        }
        #[derive(Deserialize)]
        struct Recommendations {
            #[serde(deserialize_with = "or_empty")]
            nodes: Vec<Recommendation>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Recommendation {
            user_rating: Option<String>,
            media_recommendation: Option<Recommended>,
        }
        #[derive(Deserialize)]
        struct Recommended {
            id: AnilistId,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Page {
            #[serde(deserialize_with = "or_empty")]
            media_list: Vec<Entry>,
        }
        #[derive(Deserialize)]
        struct Entry {
            status: Option<String>,
            progress: Option<u32>,
            score: Option<f64>,
            user: Option<Person>,
        }

        let data: Data = self.ask_now(SHOW_QUERY, json!({ "id": id })).await?;
        let recommendations = data.media.and_then(|media| media.recommendations);
        let votes = recommendations.into_iter().flat_map(|of| of.nodes);
        let votes = votes.filter_map(|one| {
            Some(RecommendationVote {
                anilist_id: one.media_recommendation?.id,
                vote: match one.user_rating.as_deref() {
                    Some("RATE_UP") => Vote::Up,
                    Some("RATE_DOWN") => Vote::Down,
                    _ => return None,
                },
            })
        });
        let entries = data.page.into_iter().flat_map(|page| page.media_list);
        let following = entries.filter_map(|entry| {
            let user = entry.user?;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let score = entry.score.map(|score| score.clamp(0.0, 100.0) as u32);
            Some(FollowedEntry {
                name: user.name,
                page: user.site_url,
                avatar_url: user.avatar.and_then(|avatar| avatar.medium),
                status: from_anilist_status(&entry.status?),
                progress: entry.progress.unwrap_or(0),
                score: score.filter(|score| *score > 0),
            })
        });
        Ok(ShowOnAnilist {
            following: following.collect(),
            votes: votes.collect(),
        })
    }

    pub(crate) async fn recommend(
        &self,
        show: AnilistId,
        other: AnilistId,
        vote: Vote,
    ) -> Result<(), TrackerError> {
        let variables = json!({
            "mediaId": show, "mediaRecommendationId": other, "rating": vote.rating(),
        });
        let _: Value = self.ask_now(RECOMMEND_MUTATION, variables).await?;
        Ok(())
    }

    /// The newest ones. AniList counts all of them as read from then on.
    pub(crate) async fn notifications(&self) -> Result<Vec<AnilistNotice>, TrackerError> {
        #[derive(Deserialize)]
        struct Data {
            #[serde(rename = "Page")]
            page: Page,
        }
        #[derive(Deserialize)]
        struct Page {
            #[serde(deserialize_with = "or_empty")]
            notifications: Vec<Notification>,
        }
        let data: Data = self.ask_now(NOTIFICATIONS_QUERY, json!({})).await?;
        let all = data.page.notifications.into_iter();
        Ok(all.filter_map(Notification::into_notice).collect())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Person {
    pub name: String,
    pub site_url: Option<String>,
    pub avatar: Option<SmallAvatar>,
}

#[derive(Deserialize)]
pub(crate) struct SmallAvatar {
    pub medium: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    site_url: Option<String>,
}

/// One of any kind. AniList may send kinds that were not asked for, which say nothing here.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Notification {
    #[serde(rename = "__typename")]
    kind: String,
    id: Option<i64>,
    created_at: Option<i64>,
    episode: Option<u32>,
    reason: Option<String>,
    media: Option<Show>,
    user: Option<Person>,
    activity: Option<Page>,
    thread: Option<Page>,
    comment: Option<Page>,
}

impl Notification {
    fn into_notice(self) -> Option<AnilistNotice> {
        let show = self.media.and_then(Show::named);
        let what = match self.kind.as_str() {
            "AiringNotification" => AnilistNews::Aired {
                show: show?,
                episode: self.episode?,
            },
            "RelatedMediaAdditionNotification" => AnilistNews::Related { show: show? },
            "MediaDataChangeNotification" => AnilistNews::Changed {
                show: show?,
                reason: self.reason,
            },
            "FollowingNotification" => {
                let user = self.user?;
                AnilistNews::Followed {
                    user: user.name,
                    page: user.site_url,
                }
            }
            "ActivityLikeNotification"
            | "ActivityReplyLikeNotification"
            | "ThreadLikeNotification"
            | "ThreadCommentLikeNotification" => {
                let about = [self.activity, self.comment, self.thread];
                AnilistNews::Liked {
                    user: self.user?.name,
                    page: about.into_iter().flatten().find_map(|page| page.site_url),
                }
            }
            _ => return None,
        };
        Some(AnilistNotice {
            id: self.id?,
            created_at: self.created_at?,
            what,
        })
    }
}
