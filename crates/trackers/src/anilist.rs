// SPDX-License-Identifier: GPL-3.0-or-later

//! AniList GraphQL tracker client (docs/08-metadata-and-trackers.md, AniList).

use std::sync::Arc;

use async_trait::async_trait;
use moonreel_common::http::{Response, StatusCode};
use moonreel_common::ids::{AnilistId, MalId};
use moonreel_common::random::random_hex;
use moonreel_common::time::unix_now;
use moonreel_storage::{TrackerAccount, TrackerAccountStatus, TrackerKind};
use serde::Deserialize;
use serde_json::json;
use url::Url;

use crate::line::Line;
use crate::secrets::{StoredTokens, TokenStore, get_tokens_async, set_tokens_async};
use crate::sync::{from_anilist_status, to_anilist_status};
use crate::{
    Change, EntryPatch, LoginPayload, LoginStart, RemoteEntry, Tracker, TrackerError, take_changes,
};

const DEFAULT_ENDPOINT: &str = "https://graphql.anilist.co";
const AUTHORIZE_BASE: &str = "https://anilist.co/api/v2/oauth/authorize";
const REDIRECT_URI: &str = "moonreel://auth/anilist";

const VIEWER_QUERY: &str = "query { Viewer { id name } }";

const LIST_QUERY: &str = "query ($userId: Int!) {
  MediaListCollection(userId: $userId, type: ANIME) {
    lists {
      entries {
        id
        mediaId
        status
        progress
        score(format: POINT_100)
        repeat
        updatedAt
        media { idMal }
      }
    }
  }
}";

// The one just changed first, so that a reader can stop where it was the last time.
const CHANGES_QUERY: &str = "query ($userId: Int!, $page: Int!) {
  Page(page: $page, perPage: 50) {
    pageInfo { hasNextPage }
    mediaList(userId: $userId, type: ANIME, sort: UPDATED_TIME_DESC) {
      id
      mediaId
      status
      progress
      score(format: POINT_100)
      repeat
      updatedAt
      media { idMal }
    }
  }
}";

const ENTRY_QUERY: &str = "query ($userId: Int!, $mediaId: Int!) {
  MediaList(userId: $userId, mediaId: $mediaId, type: ANIME) {
    id
    mediaId
    status
    progress
    score(format: POINT_100)
    repeat
    updatedAt
    media { idMal }
  }
}";

// A variable that is not sent leaves its argument out, and AniList keeps the field as it is.
const SAVE_MUTATION: &str = "mutation (
  $mediaId: Int!,
  $status: MediaListStatus,
  $progress: Int,
  $scoreRaw: Int,
  $repeat: Int
) {
  SaveMediaListEntry(
    mediaId: $mediaId,
    status: $status,
    progress: $progress,
    scoreRaw: $scoreRaw,
    repeat: $repeat
  ) {
    id
    mediaId
    status
    progress
    score(format: POINT_100)
    repeat
    updatedAt
  }
}";

const DELETE_MUTATION: &str = "mutation ($id: Int!) {
  DeleteMediaListEntry(id: $id) { deleted }
}";

/// One entry of a list, as each of the queries above answers it.
#[derive(Deserialize)]
struct ListEntry {
    id: i64,
    #[serde(rename = "mediaId")]
    media_id: u32,
    status: String,
    progress: Option<u32>,
    score: Option<f64>,
    repeat: Option<u32>,
    #[serde(rename = "updatedAt")]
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
        let (status, rewatching) = from_anilist_status(&self.status);
        let score = self.score.and_then(|s| {
            let rounded = s.round();
            if rounded <= 0.0 {
                None
            } else {
                Some(rounded.clamp(0.0, 100.0) as u8)
            }
        });
        RemoteEntry {
            media_id: self.media_id.to_string(),
            entry_id: Some(self.id.to_string()),
            anilist_id: Some(AnilistId(self.media_id)),
            mal_id: self.media.and_then(|m| m.id_mal).map(MalId),
            status,
            progress: self.progress.unwrap_or(0),
            score,
            started_on: None,
            finished_on: None,
            rewatches: Some(self.repeat.unwrap_or(0)),
            rewatching,
            updated_at: self.updated_at,
        }
    }
}

pub struct AnilistTracker {
    line: Line,
    tokens: Arc<dyn TokenStore>,
    endpoint: String,
    built_in_client_id: Option<String>,
}

impl AnilistTracker {
    pub fn new(line: Line, tokens: Arc<dyn TokenStore>) -> Self {
        let built_in_client_id = option_env!("MOONREEL_ANILIST_CLIENT_ID")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        Self {
            line,
            tokens,
            endpoint: DEFAULT_ENDPOINT.to_string(),
            built_in_client_id,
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

    fn begin_login(&self, client_id_override: Option<&str>) -> Result<LoginStart, TrackerError> {
        let client_id = client_id_override
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| self.built_in_client_id.clone())
            .ok_or_else(|| {
                TrackerError::NotConfigured(
                    "Set an AniList Client ID before signing in.".to_string(),
                )
            })?;
        let state = format!("al-{}", random_hex(16));
        let mut url =
            Url::parse(AUTHORIZE_BASE).map_err(|err| TrackerError::Network(err.to_string()))?;
        url.query_pairs_mut()
            .append_pair("client_id", &client_id)
            .append_pair("response_type", "token")
            .append_pair("state", &state);
        Ok(LoginStart {
            tracker: TrackerKind::Anilist,
            authorize_url: url.into(),
            redirect_uri: REDIRECT_URI.to_string(),
            state,
            code_verifier: None,
        })
    }

    async fn finish_login(
        &self,
        payload: LoginPayload,
        client_id_override: Option<&str>,
    ) -> Result<TrackerAccount, TrackerError> {
        let access_token = match payload {
            LoginPayload::Token { access_token, .. } => access_token.trim().to_string(),
            LoginPayload::Code { .. } => {
                return Err(TrackerError::Rejected(
                    "AniList expects an access token".into(),
                ));
            }
        };
        if access_token.is_empty() {
            return Err(TrackerError::Rejected("access token is empty".into()));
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
        }

        let body = json!({ "query": VIEWER_QUERY });
        let resp = self
            .line
            .send_now(|http| {
                let request = http.post(&self.endpoint)?;
                Ok(request.bearer_auth(&access_token).json(&body))
            })
            .await?;
        let data: ViewerData = read(resp).await?.ok_or_else(found_nothing)?;
        set_tokens_async(
            &self.tokens,
            TrackerKind::Anilist,
            StoredTokens {
                access_token,
                refresh_token: None,
                expires_at: None,
            },
        )
        .await?;

        Ok(TrackerAccount {
            tracker: TrackerKind::Anilist,
            username: data.viewer.name,
            user_id: data.viewer.id.to_string(),
            client_id: client_id_override
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            status: TrackerAccountStatus::Connected,
            last_synced_at: None,
            created_at: unix_now(),
        })
    }

    async fn fetch_list(&self, account: &TrackerAccount) -> Result<Vec<RemoteEntry>, TrackerError> {
        let token = self.bearer().await?;
        let user_id = user_id(account)?;

        #[derive(Deserialize)]
        struct CollectionData {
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
        Ok(out)
    }

    async fn fetch_changes(
        &self,
        account: &TrackerAccount,
        since: i64,
    ) -> Result<Vec<RemoteEntry>, TrackerError> {
        let token = self.bearer().await?;
        let user_id = user_id(account)?;

        #[derive(Deserialize)]
        struct PageData {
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
        for page in 1.. {
            let variables = json!({ "userId": user_id, "page": page });
            let data: PageData = self.graphql(&token, CHANGES_QUERY, variables).await?;
            let more = data.page.page_info.has_next_page == Some(true);
            let entries = data.page.media_list.into_iter().map(ListEntry::into_remote);
            if !take_changes(&mut out, entries, since) || !more {
                break;
            }
        }
        Ok(out)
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
        vars.insert(
            "status".into(),
            json!(to_anilist_status(patch.status, patch.rewatching)),
        );
        vars.insert("progress".into(), json!(patch.progress));
        if let Change::Set(score) = patch.score {
            vars.insert("scoreRaw".into(), json!(score.unwrap_or(0)));
        }
        if let Change::Set(count) = patch.rewatches {
            vars.insert("repeat".into(), json!(count));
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
}
