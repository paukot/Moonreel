// SPDX-License-Identifier: GPL-3.0-or-later

//! AniList GraphQL tracker client (docs/08-metadata-and-trackers.md, AniList).

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use moonreel_common::http::{Response, StatusCode};
use moonreel_common::ids::{AnilistId, MalId};
use moonreel_common::random::random_hex;
use moonreel_common::time::unix_now;
use moonreel_storage::settings::TitleLanguage;
use moonreel_storage::{
    AccountLook, EntryDetails, HIGHEST_PRIORITY, ScoreFormat, TrackerAccount, TrackerAccountStatus,
    TrackerKind, sorted,
};
use serde::Deserialize;
use serde_json::json;
use url::Url;

use crate::line::Line;
use crate::secrets::{StoredTokens, TokenStore, get_tokens_async, set_tokens_async};
use crate::sync::{from_anilist_status, to_anilist_status};
use crate::{
    Change, Client, EntryPatch, ListOptions, LoginDetails, LoginStart, RemoteEntry, RemoteList,
    Tracker, TrackerError, take_changes,
};

const DEFAULT_ENDPOINT: &str = "https://graphql.anilist.co";
const AUTHORIZE_BASE: &str = "https://anilist.co/api/v2/oauth/authorize";
pub const REDIRECT_URI: &str = "moonreel://auth/anilist";

/// What a query for the list says of the account as well, so that nothing else has to ask.
macro_rules! user {
    () => {
        "avatar { large }
    options { titleLanguage }
    unreadNotificationCount
    mediaListOptions { scoreFormat animeList { customLists } }"
    };
}

const VIEWER_QUERY: &str = concat!("query { Viewer { id name ", user!(), " } }");

/// What the entries below are asked for, wherever they are.
macro_rules! entry_fragment {
    () => {
        "fragment entry on MediaList {
  id
  mediaId
  status
  progress
  score(format: POINT_100)
  repeat
  startedAt { year month day }
  completedAt { year month day }
  notes
  private
  hiddenFromStatusLists
  priority
  customLists
  advancedScores
  updatedAt
}"
    };
}

const LIST_QUERY: &str = concat!(
    "query ($userId: Int!) {
  Viewer { ",
    user!(),
    " }
  MediaListCollection(userId: $userId, type: ANIME) {
    lists {
      entries {
        ...entry
        media { idMal }
      }
    }
  }
} ",
    entry_fragment!()
);

// The one just changed first, so that a reader can stop where it was the last time.
const CHANGES_QUERY: &str = concat!(
    "query ($userId: Int!, $page: Int!) {
  Viewer { ",
    user!(),
    " }
  Page(page: $page, perPage: 50) {
    pageInfo { hasNextPage }
    mediaList(userId: $userId, type: ANIME, sort: UPDATED_TIME_DESC) {
      ...entry
      media { idMal }
    }
  }
} ",
    entry_fragment!()
);

const ENTRY_QUERY: &str = concat!(
    "query ($userId: Int!, $mediaId: Int!) {
  MediaList(userId: $userId, mediaId: $mediaId, type: ANIME) {
    ...entry
    media { idMal }
  }
} ",
    entry_fragment!()
);

// A variable that is not sent leaves its argument out, and AniList keeps the field as it is.
const SAVE_MUTATION: &str = concat!(
    "mutation (
  $mediaId: Int!,
  $status: MediaListStatus,
  $progress: Int,
  $scoreRaw: Int,
  $repeat: Int,
  $startedAt: FuzzyDateInput,
  $completedAt: FuzzyDateInput,
  $notes: String,
  $private: Boolean,
  $hiddenFromStatusLists: Boolean,
  $priority: Int,
  $customLists: [String]
) {
  SaveMediaListEntry(
    mediaId: $mediaId,
    status: $status,
    progress: $progress,
    scoreRaw: $scoreRaw,
    repeat: $repeat,
    startedAt: $startedAt,
    completedAt: $completedAt,
    notes: $notes,
    private: $private,
    hiddenFromStatusLists: $hiddenFromStatusLists,
    priority: $priority,
    customLists: $customLists
  ) {
    ...entry
  }
} ",
    entry_fragment!()
);

const DELETE_MUTATION: &str = "mutation ($id: Int!) {
  DeleteMediaListEntry(id: $id) { deleted }
}";

const SET_LISTS_MUTATION: &str = "mutation ($names: [String]) {
  UpdateUser(animeListOptions: { customLists: $names }) {
    mediaListOptions { scoreFormat animeList { customLists } }
  }
}";

const DELETE_LIST_MUTATION: &str = "mutation ($name: String) {
  DeleteCustomList(customList: $name, type: ANIME) { deleted }
}";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct User {
    avatar: Option<Avatar>,
    options: Option<UserOptions>,
    unread_notification_count: Option<u32>,
    media_list_options: Option<MediaListOptions>,
}

#[derive(Deserialize)]
struct Avatar {
    large: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UserOptions {
    title_language: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MediaListOptions {
    score_format: Option<String>,
    anime_list: Option<AnimeListOptions>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnimeListOptions {
    custom_lists: Option<Vec<Option<String>>>,
}

impl User {
    /// None when AniList did not say: then nothing is known of the lists either.
    fn list_options(self) -> Option<ListOptions> {
        let options = self.media_list_options?;
        let score_format = options.score_format.as_deref().and_then(|name| match name {
            "POINT_100" => Some(ScoreFormat::Hundred),
            "POINT_10_DECIMAL" => Some(ScoreFormat::TenDecimal),
            "POINT_10" => Some(ScoreFormat::Ten),
            "POINT_5" => Some(ScoreFormat::Stars),
            "POINT_3" => Some(ScoreFormat::Faces),
            _ => None,
        });
        let lists = options.anime_list?.custom_lists.unwrap_or_default();
        let title_language = self.options.and_then(|options| options.title_language);
        let title_language = title_language.and_then(|name| match name.as_str() {
            "ENGLISH" | "ENGLISH_STYLISED" => Some(TitleLanguage::English),
            "ROMAJI" | "ROMAJI_STYLISED" => Some(TitleLanguage::Romaji),
            "NATIVE" | "NATIVE_STYLISED" => Some(TitleLanguage::Native),
            _ => None,
        });
        Some(ListOptions {
            look: AccountLook {
                score_format,
                avatar_url: self.avatar.and_then(|avatar| avatar.large),
                title_language,
                unread: self.unread_notification_count.unwrap_or(0),
            },
            custom_lists: lists.into_iter().flatten().collect(),
        })
    }
}

#[derive(Deserialize)]
struct FuzzyDate {
    year: Option<u32>,
    month: Option<u32>,
    day: Option<u32>,
}

/// An empty text without a date. None of one that is known only in part, which is left alone.
fn day(date: FuzzyDate) -> Option<String> {
    match (date.year, date.month, date.day) {
        (None, None, None) => Some(String::new()),
        (Some(year), Some(month), Some(day)) => Some(format!("{year:04}-{month:02}-{day:02}")),
        _ => None,
    }
}

/// Turns `2026-01-31` into what AniList takes. An empty text takes the date away.
fn fuzzy(day: &str) -> serde_json::Value {
    let mut parts = day.splitn(3, '-').map(|part| part.parse::<u32>().ok());
    let mut part = || parts.next().flatten();
    json!({ "year": part(), "month": part(), "day": part() })
}

/// One entry of a list, as each of the queries above answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListEntry {
    id: i64,
    media_id: u32,
    status: String,
    progress: Option<u32>,
    score: Option<f64>,
    repeat: Option<u32>,
    started_at: Option<FuzzyDate>,
    completed_at: Option<FuzzyDate>,
    notes: Option<String>,
    private: Option<bool>,
    hidden_from_status_lists: Option<bool>,
    priority: Option<u32>,
    /// Whether the entry is in each of the custom lists. An empty list when there are none.
    custom_lists: Option<serde_json::Value>,
    advanced_scores: Option<serde_json::Value>,
    updated_at: Option<i64>,
    media: Option<MediaIds>,
}

#[derive(Deserialize)]
struct MediaIds {
    #[serde(rename = "idMal")]
    id_mal: Option<u32>,
}

impl ListEntry {
    fn into_remote(self) -> RemoteEntry {
        let status = from_anilist_status(&self.status);
        let score = self.score.and_then(|s| {
            let rounded = s.round();
            if rounded <= 0.0 {
                None
            } else {
                Some(rounded.clamp(0.0, 100.0) as u8)
            }
        });
        let lists = self
            .custom_lists
            .as_ref()
            .and_then(|lists| lists.as_object());
        let lists = lists.into_iter().flatten();
        let lists = lists.filter(|(_, is_in)| is_in.as_bool() == Some(true));
        let lists = lists.map(|(name, _)| name.clone()).collect();
        let parts = self
            .advanced_scores
            .as_ref()
            .and_then(|parts| parts.as_object());
        let parts = parts.into_iter().flatten();
        let parts = parts.filter_map(|(name, score)| Some((name.clone(), score.as_f64()?)));
        let parts: BTreeMap<String, f64> = parts.filter(|(_, score)| *score > 0.0).collect();
        RemoteEntry {
            media_id: self.media_id.to_string(),
            entry_id: Some(self.id.to_string()),
            anilist_id: Some(AnilistId(self.media_id)),
            mal_id: self.media.and_then(|m| m.id_mal).map(MalId),
            status,
            progress: self.progress.unwrap_or(0),
            score,
            details: EntryDetails {
                started_on: self.started_at.and_then(day),
                finished_on: self.completed_at.and_then(day),
                rewatches: Some(self.repeat.unwrap_or(0)),
                notes: Some(self.notes.unwrap_or_default()),
                private: Some(self.private.unwrap_or(false)),
                hidden_from_status_lists: Some(self.hidden_from_status_lists.unwrap_or(false)),
                // AniList has room for more, and shows none of it.
                priority: Some(self.priority.unwrap_or(0).min(HIGHEST_PRIORITY)),
                tags: None,
                collections: Some(sorted(lists)),
                advanced_scores: Some(parts).filter(|parts| !parts.is_empty()),
            },
            updated_at: self.updated_at,
        }
    }
}

pub struct AnilistTracker {
    line: Line,
    tokens: Arc<dyn TokenStore>,
    endpoint: String,
}

impl AnilistTracker {
    pub fn new(line: Line, tokens: Arc<dyn TokenStore>) -> Self {
        Self {
            line,
            tokens,
            endpoint: DEFAULT_ENDPOINT.to_string(),
        }
    }

    pub fn with_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint = endpoint.into();
        self
    }

    async fn graphql<T: for<'de> Deserialize<'de>>(
        &self,
        token: &str,
        query: &str,
        variables: serde_json::Value,
    ) -> Result<T, TrackerError> {
        self.graphql_optional(token, query, variables)
            .await?
            .ok_or_else(found_nothing)
    }

    /// What a user waits for.
    pub(crate) async fn ask_now<T: for<'de> Deserialize<'de>>(
        &self,
        query: &str,
        variables: serde_json::Value,
    ) -> Result<T, TrackerError> {
        let token = self.bearer().await?;
        let body = json!({ "query": query, "variables": variables });
        let resp = self
            .line
            .send_now(|http| {
                let request = http.post(&self.endpoint)?;
                Ok(request.bearer_auth(&token).json(&body))
            })
            .await?;
        read(resp).await?.ok_or_else(found_nothing)
    }

    /// The same without anybody waiting.
    pub(crate) async fn ask_later<T: for<'de> Deserialize<'de>>(
        &self,
        query: &str,
        variables: serde_json::Value,
    ) -> Result<T, TrackerError> {
        let token = self.bearer().await?;
        self.graphql(&token, query, variables).await
    }

    /// None when AniList says "Not Found": what was asked for does not exist.
    async fn graphql_optional<T: for<'de> Deserialize<'de>>(
        &self,
        token: &str,
        query: &str,
        variables: serde_json::Value,
    ) -> Result<Option<T>, TrackerError> {
        let body = json!({ "query": query, "variables": variables });
        let resp = self
            .line
            .send(|http| {
                let request = http.post(&self.endpoint)?;
                Ok(request.bearer_auth(token).json(&body))
            })
            .await?;
        read(resp).await
    }

    async fn bearer(&self) -> Result<String, TrackerError> {
        get_tokens_async(&self.tokens, TrackerKind::Anilist)
            .await?
            .map(|t| t.access_token)
            .ok_or_else(|| TrackerError::AuthExpired("not signed in to AniList".into()))
    }
}

fn authorize_url(client_id: &str, state: &str) -> Result<String, TrackerError> {
    let query = [
        ("client_id", client_id),
        ("response_type", "token"),
        ("state", state),
    ];
    let url = Url::parse_with_params(AUTHORIZE_BASE, query);
    Ok(url
        .map_err(|err| TrackerError::Network(err.to_string()))?
        .into())
}

/// When a token runs out: AniList's are JSON Web Tokens and say it themselves. Nothing rests on
/// it but a reminder, so the signature is not looked at.
fn end_of(token: &str) -> Option<i64> {
    #[derive(Deserialize)]
    struct Claims {
        // Some issuers add a fraction.
        exp: f64,
    }
    let claims = token.split('.').nth(1)?;
    let claims = URL_SAFE_NO_PAD.decode(claims.trim_end_matches('=')).ok()?;
    let claims: Claims = serde_json::from_slice(&claims).ok()?;
    #[allow(clippy::cast_possible_truncation)]
    Some(claims.exp as i64)
}

fn found_nothing() -> TrackerError {
    TrackerError::Rejected("AniList found nothing".into())
}

fn user_id(account: &TrackerAccount) -> Result<i64, TrackerError> {
    let id = account.user_id.parse();
    id.map_err(|_| TrackerError::Rejected("invalid AniList user_id".into()))
}

/// The data of an answer. None when AniList says "Not Found".
async fn read<T: for<'de> Deserialize<'de>>(resp: Response) -> Result<Option<T>, TrackerError> {
    let status = resp.status();
    if status == StatusCode::UNAUTHORIZED {
        return Err(TrackerError::AuthExpired("AniList returned 401".into()));
    }
    if status.is_server_error() {
        return Err(TrackerError::Network(format!(
            "AniList server error: {status}"
        )));
    }
    if status == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(TrackerError::Rejected(format!(
            "AniList HTTP {status}: {body}"
        )));
    }

    #[derive(Deserialize)]
    struct Envelope<D> {
        data: Option<D>,
        errors: Option<Vec<GqlError>>,
    }
    #[derive(Deserialize)]
    struct GqlError {
        message: String,
        status: Option<u16>,
    }

    let env: Envelope<T> = resp
        .json()
        .await
        .map_err(|err| TrackerError::Network(format!("AniList JSON decode: {err}")))?;
    if let Some(errors) = env.errors
        && !errors.is_empty()
    {
        if errors.iter().all(|e| e.status == Some(404)) {
            return Ok(None);
        }
        let joined = errors
            .into_iter()
            .map(|e| e.message)
            .collect::<Vec<_>>()
            .join("; ");
        return Err(TrackerError::Rejected(joined));
    }
    env.data
        .map(Some)
        .ok_or_else(|| TrackerError::Rejected("AniList returned empty data".into()))
}

#[async_trait]
impl Tracker for AnilistTracker {
    fn id(&self) -> TrackerKind {
        TrackerKind::Anilist
    }

    fn begin_login(
        &self,
        client: Client<'_>,
        _loopback: Option<&str>,
    ) -> Result<LoginStart, TrackerError> {
        let state = format!("al-{}", random_hex(16));
        let details = LoginDetails {
            client_id: client.id.to_owned(),
            redirect_uri: REDIRECT_URI.to_owned(),
            code_verifier: None,
            state,
        };
        Ok(LoginStart {
            tracker: TrackerKind::Anilist,
            authorize_url: authorize_url(client.id, &details.state)?,
            paste_url: client
                .paste_id
                .map(|id| authorize_url(id, &details.state))
                .transpose()?,
            details,
        })
    }

    async fn finish_login(
        &self,
        credential: String,
        login: &LoginDetails,
    ) -> Result<TrackerAccount, TrackerError> {
        if credential.is_empty() {
            return Err(TrackerError::Rejected("the access token is empty".into()));
        }

        #[derive(Deserialize)]
        struct ViewerData {
            #[serde(rename = "Viewer")]
            viewer: Viewer,
        }
        #[derive(Deserialize)]
        struct Viewer {
            id: i64,
            name: String,
            #[serde(flatten)]
            user: User,
        }

        let body = json!({ "query": VIEWER_QUERY });
        let resp = self
            .line
            .send_now(|http| {
                let request = http.post(&self.endpoint)?;
                Ok(request.bearer_auth(&credential).json(&body))
            })
            .await?;
        let data: ViewerData = read(resp).await?.ok_or_else(found_nothing)?;
        let ends_at = end_of(&credential);
        set_tokens_async(
            &self.tokens,
            TrackerKind::Anilist,
            StoredTokens {
                access_token: credential,
                refresh_token: None,
                expires_at: ends_at,
                lasts_s: None,
            },
        )
        .await?;

        let look = data.viewer.user.list_options();
        let look = look.map(|options| options.look).unwrap_or_default();
        Ok(TrackerAccount {
            tracker: TrackerKind::Anilist,
            username: data.viewer.name,
            user_id: data.viewer.id.to_string(),
            client_id: Some(login.client_id.clone()),
            status: TrackerAccountStatus::Connected,
            last_synced_at: None,
            created_at: unix_now(),
            signed_in_until: ends_at,
            score_format: look.score_format,
            avatar_url: look.avatar_url,
            title_language: look.title_language,
            unread: look.unread,
        })
    }

    async fn fetch_list(&self, account: &TrackerAccount) -> Result<RemoteList, TrackerError> {
        let token = self.bearer().await?;
        let user_id = user_id(account)?;

        #[derive(Deserialize)]
        struct CollectionData {
            #[serde(rename = "Viewer")]
            viewer: Option<User>,
            #[serde(rename = "MediaListCollection")]
            collection: Option<Collection>,
        }
        #[derive(Deserialize)]
        struct Collection {
            lists: Vec<MediaList>,
        }
        #[derive(Deserialize)]
        struct MediaList {
            entries: Vec<ListEntry>,
        }

        let data: CollectionData = self
            .graphql(&token, LIST_QUERY, json!({ "userId": user_id }))
            .await?;

        let mut out = Vec::new();
        if let Some(collection) = data.collection {
            for list in collection.lists {
                out.extend(list.entries.into_iter().map(ListEntry::into_remote));
            }
        }
        Ok(RemoteList {
            entries: out,
            options: data.viewer.and_then(User::list_options),
        })
    }

    async fn fetch_changes(
        &self,
        account: &TrackerAccount,
        since: i64,
    ) -> Result<RemoteList, TrackerError> {
        let token = self.bearer().await?;
        let user_id = user_id(account)?;

        #[derive(Deserialize)]
        struct PageData {
            #[serde(rename = "Viewer")]
            viewer: Option<User>,
            #[serde(rename = "Page")]
            page: ListPage,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct ListPage {
            page_info: PageInfo,
            media_list: Vec<ListEntry>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct PageInfo {
            has_next_page: Option<bool>,
        }

        let mut out = Vec::new();
        let mut options = None;
        for page in 1.. {
            let variables = json!({ "userId": user_id, "page": page });
            let data: PageData = self.graphql(&token, CHANGES_QUERY, variables).await?;
            options = options.or(data.viewer.and_then(User::list_options));
            let more = data.page.page_info.has_next_page == Some(true);
            let entries = data.page.media_list.into_iter().map(ListEntry::into_remote);
            if !take_changes(&mut out, entries, since) || !more {
                break;
            }
        }
        Ok(RemoteList {
            entries: out,
            options,
        })
    }

    async fn fetch_entry(
        &self,
        account: &TrackerAccount,
        media_id: &str,
    ) -> Result<Option<RemoteEntry>, TrackerError> {
        let token = self.bearer().await?;
        let user_id = user_id(account)?;
        let media_id: u32 = media_id.parse().map_err(|_| TrackerError::NotOnService)?;

        #[derive(Deserialize)]
        struct EntryData {
            #[serde(rename = "MediaList")]
            entry: Option<ListEntry>,
        }

        let data: Option<EntryData> = self
            .graphql_optional(
                &token,
                ENTRY_QUERY,
                json!({ "userId": user_id, "mediaId": media_id }),
            )
            .await?;
        Ok(data.and_then(|data| data.entry).map(ListEntry::into_remote))
    }

    async fn upsert(
        &self,
        _account: &TrackerAccount,
        media_id: &str,
        patch: &EntryPatch,
    ) -> Result<RemoteEntry, TrackerError> {
        let token = self.bearer().await?;
        let media_id_num: u32 = media_id.parse().map_err(|_| TrackerError::NotOnService)?;

        #[derive(Deserialize)]
        struct SaveData {
            #[serde(rename = "SaveMediaListEntry")]
            saved: ListEntry,
        }

        let mut vars = serde_json::Map::new();
        vars.insert("mediaId".into(), json!(media_id_num));
        vars.insert("status".into(), json!(to_anilist_status(patch.status)));
        vars.insert("progress".into(), json!(patch.progress));
        if let Change::Set(score) = patch.score {
            vars.insert("scoreRaw".into(), json!(score.unwrap_or(0)));
        }
        let details = &patch.details;
        let more = [
            ("repeat", details.rewatches.map(|count| json!(count))),
            ("startedAt", details.started_on.as_deref().map(fuzzy)),
            ("completedAt", details.finished_on.as_deref().map(fuzzy)),
            ("notes", details.notes.as_ref().map(|notes| json!(notes))),
            ("private", details.private.map(|private| json!(private))),
            (
                "hiddenFromStatusLists",
                details.hidden_from_status_lists.map(|hidden| json!(hidden)),
            ),
            ("priority", details.priority.map(|priority| json!(priority))),
            (
                "customLists",
                details.collections.as_ref().map(|names| json!(names)),
            ),
        ];
        for (name, value) in more {
            if let Some(value) = value {
                vars.insert(name.into(), value);
            }
        }
        let data: SaveData = self.graphql(&token, SAVE_MUTATION, vars.into()).await?;
        Ok(data.saved.into_remote())
    }

    async fn delete(
        &self,
        _account: &TrackerAccount,
        _media_id: &str,
        entry_id: Option<&str>,
    ) -> Result<(), TrackerError> {
        let token = self.bearer().await?;
        let id: i64 = entry_id
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| TrackerError::Rejected("missing AniList entry ID for delete".into()))?;
        let _: serde_json::Value = self
            .graphql(&token, DELETE_MUTATION, json!({ "id": id }))
            .await?;
        Ok(())
    }

    async fn add_custom_lists(
        &self,
        _account: &TrackerAccount,
        names: &[String],
    ) -> Result<Vec<String>, TrackerError> {
        #[derive(Deserialize)]
        struct ViewerData {
            #[serde(rename = "Viewer")]
            viewer: User,
        }
        #[derive(Deserialize)]
        struct UpdateData {
            #[serde(rename = "UpdateUser")]
            user: User,
        }
        let lists_of = |user: User| {
            let unsaid = || TrackerError::Rejected("AniList did not name the custom lists".into());
            Ok::<_, TrackerError>(user.list_options().ok_or_else(unsaid)?.custom_lists)
        };

        let token = self.bearer().await?;
        // The names replace those that are there, so what was made on AniList meanwhile has to
        // be among them.
        let data: ViewerData = self.graphql(&token, VIEWER_QUERY, json!({})).await?;
        let mut all = lists_of(data.viewer)?;
        for name in names {
            if !all.contains(name) {
                all.push(name.clone());
            }
        }
        let variables = json!({ "names": all });
        let data: UpdateData = self.graphql(&token, SET_LISTS_MUTATION, variables).await?;
        lists_of(data.user)
    }

    async fn delete_custom_list(
        &self,
        _account: &TrackerAccount,
        name: &str,
    ) -> Result<(), TrackerError> {
        let token = self.bearer().await?;
        // One that is gone already is what was asked for.
        let _: Option<serde_json::Value> = self
            .graphql_optional(&token, DELETE_LIST_MUTATION, json!({ "name": name }))
            .await?;
        Ok(())
    }
}
