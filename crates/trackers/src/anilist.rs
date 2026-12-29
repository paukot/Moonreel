// SPDX-License-Identifier: GPL-3.0-or-later

//! AniList GraphQL tracker client (docs/08-metadata-and-trackers.md, AniList).

use std::sync::Arc;

use async_trait::async_trait;
use moonreel_common::http::{HttpClient, StatusCode, header};
use moonreel_common::ids::{AnilistId, MalId};
use moonreel_common::random::random_hex;
use moonreel_common::time::unix_now;
use moonreel_storage::{TrackerAccount, TrackerAccountStatus, TrackerKind};
use serde::Deserialize;
use serde_json::json;
use url::Url;

use crate::secrets::{StoredTokens, TokenStore, get_tokens_async, set_tokens_async};
use crate::sync::{from_anilist_status, to_anilist_status};
use crate::{EntryPatch, LoginPayload, LoginStart, RemoteEntry, Tracker, TrackerError};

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

pub struct AnilistTracker {
    http: HttpClient,
    tokens: Arc<dyn TokenStore>,
    endpoint: String,
    built_in_client_id: Option<String>,
}

impl AnilistTracker {
    pub fn new(http: HttpClient, tokens: Arc<dyn TokenStore>) -> Self {
        let built_in_client_id = option_env!("MOONREEL_ANILIST_CLIENT_ID")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        Self {
            http,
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
        let req = self
            .http
            .post(&self.endpoint)
            .map_err(|err| TrackerError::Network(err.to_string()))?
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .json(&json!({ "query": query, "variables": variables }));
        let resp = req
            .send()
            .await
            .map_err(|err| TrackerError::Network(err.to_string()))?;
        let status = resp.status();
        if status == StatusCode::UNAUTHORIZED {
            return Err(TrackerError::AuthExpired("AniList returned 401".into()));
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            let retry_after_s = resp
                .headers()
                .get(header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok());
            return Err(TrackerError::RateLimited { retry_after_s });
        }
        if status.is_server_error() {
            return Err(TrackerError::Network(format!(
                "AniList server error: {status}"
            )));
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
        }

        let env: Envelope<T> = resp
            .json()
            .await
            .map_err(|err| TrackerError::Network(format!("AniList JSON decode: {err}")))?;
        if let Some(errors) = env.errors
            && !errors.is_empty()
        {
            let joined = errors
                .into_iter()
                .map(|e| e.message)
                .collect::<Vec<_>>()
                .join("; ");
            return Err(TrackerError::Rejected(joined));
        }
        env.data
            .ok_or_else(|| TrackerError::Rejected("AniList returned empty data".into()))
    }

    async fn bearer(&self) -> Result<String, TrackerError> {
        get_tokens_async(&self.tokens, TrackerKind::Anilist)
            .await?
            .map(|t| t.access_token)
            .ok_or_else(|| TrackerError::AuthExpired("not signed in to AniList".into()))
    }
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
            LoginPayload::Token { access_token } => access_token.trim().to_string(),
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

        let data: ViewerData = self.graphql(&access_token, VIEWER_QUERY, json!({})).await?;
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
        let user_id: i64 = account
            .user_id
            .parse()
            .map_err(|_| TrackerError::Rejected("invalid AniList user_id".into()))?;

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
            entries: Vec<Entry>,
        }
        #[derive(Deserialize)]
        struct Entry {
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

        let data: CollectionData = self
            .graphql(&token, LIST_QUERY, json!({ "userId": user_id }))
            .await?;

        let mut out = Vec::new();
        if let Some(collection) = data.collection {
            for list in collection.lists {
                for entry in list.entries {
                    let (status, rewatching) = from_anilist_status(&entry.status);
                    let score = entry.score.and_then(|s| {
                        let rounded = s.round();
                        if rounded <= 0.0 {
                            None
                        } else {
                            Some(rounded.clamp(0.0, 100.0) as u8)
                        }
                    });
                    out.push(RemoteEntry {
                        media_id: entry.media_id.to_string(),
                        entry_id: Some(entry.id.to_string()),
                        anilist_id: Some(AnilistId(entry.media_id)),
                        mal_id: entry.media.and_then(|m| m.id_mal).map(MalId),
                        status,
                        progress: entry.progress.unwrap_or(0),
                        score,
                        started_on: None,
                        finished_on: None,
                        rewatches: entry.repeat.unwrap_or(0),
                        rewatching,
                        updated_at: entry.updated_at,
                    });
                }
            }
        }
        Ok(out)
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
            saved: SavedEntry,
        }
        #[derive(Deserialize)]
        struct SavedEntry {
            id: i64,
            #[serde(rename = "mediaId")]
            media_id: u32,
            status: String,
            progress: Option<u32>,
            score: Option<f64>,
            repeat: Option<u32>,
            #[serde(rename = "updatedAt")]
            updated_at: Option<i64>,
        }

        let vars = json!({
            "mediaId": media_id_num,
            "status": to_anilist_status(patch.status, patch.rewatching),
            "progress": patch.progress,
            "scoreRaw": patch.score.unwrap_or(0),
            "repeat": patch.rewatches,
        });
        let data: SaveData = self.graphql(&token, SAVE_MUTATION, vars).await?;
        let saved = data.saved;
        let (status, rewatching) = from_anilist_status(&saved.status);
        let score = saved.score.and_then(|s| {
            let rounded = s.round();
            if rounded <= 0.0 {
                None
            } else {
                Some(rounded.clamp(0.0, 100.0) as u8)
            }
        });
        Ok(RemoteEntry {
            media_id: saved.media_id.to_string(),
            entry_id: Some(saved.id.to_string()),
            anilist_id: Some(AnilistId(saved.media_id)),
            mal_id: None,
            status,
            progress: saved.progress.unwrap_or(0),
            score,
            started_on: patch.started_on.clone(),
            finished_on: patch.finished_on.clone(),
            rewatches: saved.repeat.unwrap_or(0),
            rewatching,
            updated_at: saved.updated_at,
        })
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
