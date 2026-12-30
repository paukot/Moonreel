// SPDX-License-Identifier: GPL-3.0-or-later

//! What the people an AniList user follows do there, and the one thing that can be said to it: a
//! like (docs/08-metadata-and-trackers.md, The AniList account).

use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use crate::TrackerError;
use crate::anilist::AnilistTracker;
use crate::anilist_account::{NamedShow, Person, Show, or_empty};

const ACTIVITY_QUERY: &str = "query ($page: Int) {
  Page(page: $page, perPage: 25) {
    pageInfo { hasNextPage }
    activities(isFollowing: true, type_in: [ANIME_LIST], sort: ID_DESC) {
      ... on ListActivity {
        id
        status
        progress
        createdAt
        siteUrl
        replyCount
        likeCount
        isLiked
        user { name siteUrl avatar { medium } }
        media { id isAdult title { romaji english native } }
      }
    }
  }
}";

const FOLLOWING_QUERY: &str = "query ($page: Int, $userId: Int!) {
  Page(page: $page, perPage: 50) {
    pageInfo { hasNextPage }
    following(userId: $userId, sort: USERNAME) { name siteUrl avatar { medium } }
  }
}";

const LIKED_QUERY: &str = "query ($id: Int) {
  Activity(id: $id) { ... on ListActivity { isLiked likeCount } }
}";

const LIKE_MUTATION: &str = "mutation ($id: Int) {
  ToggleLikeV2(id: $id, type: ACTIVITY) { ... on ListActivity { isLiked likeCount } }
}";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AnilistPerson {
    pub name: String,
    pub page: Option<String>,
    pub avatar_url: Option<String>,
}

impl From<Person> for AnilistPerson {
    fn from(person: Person) -> Self {
        Self {
            name: person.name,
            page: person.site_url,
            avatar_url: person.avatar.and_then(|avatar| avatar.medium),
        }
    }
}

/// What somebody did to a show of their list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AnilistActivity {
    pub id: u32,
    pub by: AnilistPerson,
    pub did: ActivityKind,
    pub show: NamedShow,
    #[ts(type = "number")]
    pub at: i64,
    pub page: Option<String>,
    pub replies: u32,
    pub likes: ActivityLikes,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ActivityKind {
    /// One episode, such as `3`, or several, such as `1 - 4`.
    Watched {
        episodes: String,
    },
    Rewatched {
        episodes: String,
    },
    Completed,
    CompletedAgain,
    Planned,
    Paused,
    Dropped,
    /// In the words of AniList, which are English.
    Other {
        words: String,
    },
}

impl ActivityKind {
    fn of(status: String, progress: Option<String>) -> Self {
        match (status.as_str(), progress) {
            ("watched episode", Some(episodes)) => Self::Watched { episodes },
            ("rewatched episode", Some(episodes)) => Self::Rewatched { episodes },
            ("completed", _) => Self::Completed,
            ("rewatched", _) => Self::CompletedAgain,
            ("plans to watch", _) => Self::Planned,
            ("paused watching", _) => Self::Paused,
            ("dropped", _) => Self::Dropped,
            (_, progress) => Self::Other {
                words: progress.map_or(status.clone(), |of| format!("{status} {of}")),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ActivityLikes {
    pub count: u32,
    /// Whether the user is among them.
    pub own: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ActivityPage {
    pub activities: Vec<AnilistActivity>,
    pub has_next_page: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct FollowingPage {
    pub people: Vec<AnilistPerson>,
    pub has_next_page: bool,
}

#[derive(Deserialize)]
struct Data<T> {
    #[serde(rename = "Page")]
    page: T,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: Option<bool>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Likes {
    is_liked: Option<bool>,
    like_count: Option<u32>,
}

impl From<Likes> for ActivityLikes {
    fn from(likes: Likes) -> Self {
        Self {
            count: likes.like_count.unwrap_or(0),
            own: likes.is_liked == Some(true),
        }
    }
}

/// Of another kind than was asked for, it has none of these.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListActivity {
    id: Option<u32>,
    status: Option<String>,
    progress: Option<String>,
    created_at: Option<i64>,
    site_url: Option<String>,
    reply_count: Option<u32>,
    #[serde(flatten)]
    likes: Likes,
    user: Option<Person>,
    media: Option<Show>,
}

impl ListActivity {
    fn into_activity(self) -> Option<AnilistActivity> {
        Some(AnilistActivity {
            id: self.id?,
            by: self.user?.into(),
            did: ActivityKind::of(self.status?, self.progress),
            show: self.media?.named()?,
            at: self.created_at?,
            page: self.site_url,
            replies: self.reply_count.unwrap_or(0),
            likes: self.likes.into(),
        })
    }
}

impl AnilistTracker {
    /// What the user and those they follow did with their lists, the newest first.
    pub(crate) async fn activity(&self, page: u32) -> Result<ActivityPage, TrackerError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Page {
            page_info: PageInfo,
            #[serde(deserialize_with = "or_empty")]
            activities: Vec<ListActivity>,
        }
        let asked = json!({ "page": page });
        let data: Data<Page> = self.ask_now(ACTIVITY_QUERY, asked).await?;
        let all = data.page.activities.into_iter();
        Ok(ActivityPage {
            activities: all.filter_map(ListActivity::into_activity).collect(),
            has_next_page: data.page.page_info.has_next_page == Some(true),
        })
    }

    pub(crate) async fn following(
        &self,
        user: u32,
        page: u32,
    ) -> Result<FollowingPage, TrackerError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Page {
            page_info: PageInfo,
            #[serde(deserialize_with = "or_empty")]
            following: Vec<Person>,
        }
        let asked = json!({ "page": page, "userId": user });
        let data: Data<Page> = self.ask_now(FOLLOWING_QUERY, asked).await?;
        Ok(FollowingPage {
            people: data.page.following.into_iter().map(Into::into).collect(),
            has_next_page: data.page.page_info.has_next_page == Some(true),
        })
    }

    /// AniList can only turn a like round, and what the page knows may be old. So it is asked first
    /// how it stands there.
    pub(crate) async fn like(&self, id: u32, on: bool) -> Result<ActivityLikes, TrackerError> {
        #[derive(Deserialize)]
        struct Before {
            #[serde(rename = "Activity")]
            of: Likes,
        }
        #[derive(Deserialize)]
        struct After {
            #[serde(rename = "ToggleLikeV2")]
            of: Likes,
        }
        let asked = json!({ "id": id });
        let before: Before = self.ask_now(LIKED_QUERY, asked.clone()).await?;
        let before = ActivityLikes::from(before.of);
        if before.own == on {
            return Ok(before);
        }
        let after: After = self.ask_now(LIKE_MUTATION, asked).await?;
        Ok(after.of.into())
    }
}
