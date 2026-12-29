// SPDX-License-Identifier: GPL-3.0-or-later

//! MyAnimeList OAuth2 (PKCE `plain`) tracker client (docs/08-metadata-and-trackers.md, MyAnimeList).
//!
//! No MAL client ID is ever committed to the repository; it comes from build-time
//! `MOONREEL_MAL_CLIENT_ID` or the user's own client ID in Settings → Trackers.

use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use moonreel_common::http::{HttpClient, StatusCode, header};
use moonreel_common::ids::MalId;
use moonreel_common::random::random_hex;
use moonreel_common::time::unix_now;
use moonreel_storage::{TrackerAccount, TrackerAccountStatus, TrackerKind};
use serde::Deserialize;
use url::Url;

use crate::secrets::{StoredTokens, TokenStore, get_tokens_async, set_tokens_async};
use crate::sync::{from_mal_status, score_from_mal, score_to_mal, to_mal_status};
use crate::{Change, EntryPatch, LoginPayload, LoginStart, RemoteEntry, Tracker, TrackerError};

const AUTHORIZE_BASE: &str = "https://myanimelist.net/v1/oauth2/authorize";
const DEFAULT_TOKEN_URL: &str = "https://myanimelist.net/v1/oauth2/token";
const DEFAULT_API_BASE: &str = "https://api.myanimelist.net/v2";
const REDIRECT_URI: &str = "moonreel://auth/mal";

/// The user's entry for a show, as the list, a show and an update answer it.
#[derive(Deserialize)]
struct ListStatus {
    status: String,
    score: Option<u8>,
    num_episodes_watched: Option<u32>,
    is_rewatching: Option<bool>,
    /// Not among the fields a list sends unasked.
    num_times_rewatched: Option<u32>,
}

impl ListStatus {
    fn into_remote(self, mal_id: u32) -> RemoteEntry {
        RemoteEntry {
            media_id: mal_id.to_string(),
            entry_id: None,
            anilist_id: None,
            mal_id: Some(MalId(mal_id)),
            status: from_mal_status(&self.status),
            progress: self.num_episodes_watched.unwrap_or(0),
            score: score_from_mal(self.score.unwrap_or(0)),
            started_on: None,
            finished_on: None,
            rewatches: self.num_times_rewatched,
            rewatching: self.is_rewatching.unwrap_or(false),
            updated_at: None,
        }
    }
}

pub struct MalTracker {
    http: HttpClient,
    tokens: Arc<dyn TokenStore>,
    token_url: String,
    api_base: String,
    built_in_client_id: Option<String>,
}

impl MalTracker {
    pub fn new(http: HttpClient, tokens: Arc<dyn TokenStore>) -> Self {
        let built_in_client_id = option_env!("MOONREEL_MAL_CLIENT_ID")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        Self {
            http,
            tokens,
            token_url: DEFAULT_TOKEN_URL.to_string(),
            api_base: DEFAULT_API_BASE.to_string(),
            built_in_client_id,
        }
    }

    pub fn with_endpoints(
        mut self,
        token_url: impl Into<String>,
        api_base: impl Into<String>,
    ) -> Self {
        self.token_url = token_url.into();
        self.api_base = api_base.into();
        self
    }

    fn effective_client_id(&self, override_id: Option<&str>) -> Result<String, TrackerError> {
        override_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| self.built_in_client_id.clone())
            .ok_or_else(|| {
                TrackerError::NotConfigured(
                    "Enter your MyAnimeList Client ID in Settings → Trackers.".to_string(),
                )
            })
    }

    async fn bearer(&self, account: &TrackerAccount) -> Result<String, TrackerError> {
        let stored = get_tokens_async(&self.tokens, TrackerKind::Mal)
            .await?
            .ok_or_else(|| TrackerError::AuthExpired("not signed in to MyAnimeList".into()))?;

        // Refresh proactively if within 60 seconds of expiry and a refresh token is stored.
        let expiring = stored
            .expires_at
            .is_some_and(|exp| exp <= unix_now().saturating_add(60));
        if expiring && let Some(refresh_token) = stored.refresh_token.as_deref() {
            return self
                .refresh_access_token(refresh_token, account.client_id.as_deref())
                .await;
        }
        Ok(stored.access_token)
    }

    async fn refresh_access_token(
        &self,
        refresh_token: &str,
        client_id_override: Option<&str>,
    ) -> Result<String, TrackerError> {
        let client_id = self.effective_client_id(client_id_override)?;
        let resp = self
            .http
            .post(&self.token_url)
            .map_err(|err| TrackerError::Network(err.to_string()))?
            .form(&[
                ("grant_type", "refresh_token"),
                ("client_id", client_id.as_str()),
                ("refresh_token", refresh_token),
            ])
            .send()
            .await
            .map_err(|err| TrackerError::Network(err.to_string()))?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(Self::map_error_status(status, &body));
        }

        #[derive(Deserialize)]
        struct RefreshResponse {
            access_token: String,
            refresh_token: Option<String>,
            expires_in: Option<i64>,
        }
        let refreshed: RefreshResponse = resp
            .json()
            .await
            .map_err(|err| TrackerError::Network(format!("MAL refresh decode: {err}")))?;
        let expires_at = refreshed.expires_in.map(|secs| unix_now() + secs);
        let access_token = refreshed.access_token.clone();
        set_tokens_async(
            &self.tokens,
            TrackerKind::Mal,
            StoredTokens {
                access_token: refreshed.access_token,
                refresh_token: refreshed
                    .refresh_token
                    .or_else(|| Some(refresh_token.to_string())),
                expires_at,
            },
        )
        .await?;
        Ok(access_token)
    }

    fn map_error_status(status: StatusCode, body: &str) -> TrackerError {
        let lower = body.to_ascii_lowercase();
        if (status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN)
            && (lower.contains("invalid_client") || lower.contains("client_id"))
        {
            return TrackerError::ClientRevoked(format!("MAL rejected client ID: {body}"));
        }
        if status == StatusCode::UNAUTHORIZED {
            return TrackerError::AuthExpired("MyAnimeList returned 401".into());
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            return TrackerError::RateLimited {
                retry_after_s: Some(60),
            };
        }
        if status.is_server_error() {
            return TrackerError::Network(format!("MyAnimeList server error: {status}"));
        }
        TrackerError::Rejected(format!("MyAnimeList HTTP {status}: {body}"))
    }
}

/// Generates a 64-character cryptographically random URL-safe PKCE `plain` verifier
/// (43–128 chars required by MAL).
fn make_pkce_verifier() -> String {
    random_hex(32)
}

#[async_trait]
impl Tracker for MalTracker {
    fn id(&self) -> TrackerKind {
        TrackerKind::Mal
    }

    fn begin_login(&self, client_id_override: Option<&str>) -> Result<LoginStart, TrackerError> {
        let client_id = self.effective_client_id(client_id_override)?;
        let verifier = make_pkce_verifier();
        let state = format!("mal-{}", random_hex(16));
        let mut url =
            Url::parse(AUTHORIZE_BASE).map_err(|err| TrackerError::Network(err.to_string()))?;
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &client_id)
            .append_pair("state", &state)
            .append_pair("code_challenge", &verifier)
            .append_pair("code_challenge_method", "plain")
            .append_pair("redirect_uri", REDIRECT_URI);
        Ok(LoginStart {
            tracker: TrackerKind::Mal,
            authorize_url: url.into(),
            redirect_uri: REDIRECT_URI.to_string(),
            state,
            code_verifier: Some(verifier),
        })
    }

    async fn finish_login(
        &self,
        payload: LoginPayload,
        client_id_override: Option<&str>,
    ) -> Result<TrackerAccount, TrackerError> {
        let (code, code_verifier, payload_client_id) = match payload {
            LoginPayload::Code {
                code,
                code_verifier,
                client_id,
                ..
            } => (code.trim().to_string(), code_verifier, client_id),
            LoginPayload::Token { .. } => {
                return Err(TrackerError::Rejected(
                    "MyAnimeList requires an authorization code".into(),
                ));
            }
        };
        let effective_override = payload_client_id.as_deref().or(client_id_override);
        let client_id = self.effective_client_id(effective_override)?;

        let resp = self
            .http
            .post(&self.token_url)
            .map_err(|err| TrackerError::Network(err.to_string()))?
            .form(&[
                ("grant_type", "authorization_code"),
                ("client_id", client_id.as_str()),
                ("code", code.as_str()),
                ("code_verifier", code_verifier.as_str()),
                ("redirect_uri", REDIRECT_URI),
            ])
            .send()
            .await
            .map_err(|err| TrackerError::Network(err.to_string()))?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(Self::map_error_status(status, &body));
        }

        #[derive(Deserialize)]
        struct TokenResponse {
            access_token: String,
            refresh_token: Option<String>,
            expires_in: Option<i64>,
        }
        let tokens: TokenResponse = resp
            .json()
            .await
            .map_err(|err| TrackerError::Network(format!("MAL token decode: {err}")))?;
        let expires_at = tokens.expires_in.map(|secs| unix_now() + secs);

        // Fetch @me profile to record username and user_id.
        let me_url = format!("{}/users/@me", self.api_base);
        let me_resp = self
            .http
            .get(&me_url)
            .map_err(|err| TrackerError::Network(err.to_string()))?
            .header(
                header::AUTHORIZATION,
                format!("Bearer {}", tokens.access_token),
            )
            .send()
            .await
            .map_err(|err| TrackerError::Network(err.to_string()))?;
        let me_status = me_resp.status();
        if !me_status.is_success() {
            let body = me_resp.text().await.unwrap_or_default();
            return Err(Self::map_error_status(me_status, &body));
        }

        #[derive(Deserialize)]
        struct Me {
            id: i64,
            name: String,
        }
        let me: Me = me_resp
            .json()
            .await
            .map_err(|err| TrackerError::Network(format!("MAL @me decode: {err}")))?;

        set_tokens_async(
            &self.tokens,
            TrackerKind::Mal,
            StoredTokens {
                access_token: tokens.access_token,
                refresh_token: tokens.refresh_token,
                expires_at,
            },
        )
        .await?;

        Ok(TrackerAccount {
            tracker: TrackerKind::Mal,
            username: me.name,
            user_id: me.id.to_string(),
            client_id: Some(client_id),
            status: TrackerAccountStatus::Connected,
            last_synced_at: None,
            created_at: unix_now(),
        })
    }

    async fn fetch_list(&self, account: &TrackerAccount) -> Result<Vec<RemoteEntry>, TrackerError> {
        const MAX_PAGES: usize = 50;
        let token = self.bearer(account).await?;
        let mut next_url = Some(format!(
            "{}/users/@me/animelist?fields=list_status&limit=1000&nsfw=true",
            self.api_base
        ));
        let mut seen_urls = HashSet::new();
        let mut pages = 0usize;
        let mut out = Vec::new();

        #[derive(Deserialize)]
        struct Page {
            data: Vec<Item>,
            paging: Option<Paging>,
        }
        #[derive(Deserialize)]
        struct Paging {
            next: Option<String>,
        }
        #[derive(Deserialize)]
        struct Item {
            node: Node,
            list_status: ListStatus,
        }
        #[derive(Deserialize)]
        struct Node {
            id: u32,
        }

        while let Some(url) = next_url.take() {
            if pages >= MAX_PAGES || !seen_urls.insert(url.clone()) {
                tracing::warn!(pages, "stopping MAL list pagination after limit or cycle");
                break;
            }
            pages += 1;
            let resp = self
                .http
                .get(&url)
                .map_err(|err| TrackerError::Network(err.to_string()))?
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .send()
                .await
                .map_err(|err| TrackerError::Network(err.to_string()))?;
            let status = resp.status();
            if !status.is_success() {
                let body = resp.text().await.unwrap_or_default();
                return Err(Self::map_error_status(status, &body));
            }
            let page: Page = resp
                .json()
                .await
                .map_err(|err| TrackerError::Network(format!("MAL list decode: {err}")))?;
            out.extend(
                page.data
                    .into_iter()
                    .map(|item| item.list_status.into_remote(item.node.id)),
            );
            next_url = page.paging.and_then(|p| p.next);
        }

        Ok(out)
    }

    async fn fetch_entry(
        &self,
        account: &TrackerAccount,
        media_id: &str,
    ) -> Result<Option<RemoteEntry>, TrackerError> {
        let token = self.bearer(account).await?;
        let mal_id: u32 = media_id.parse().map_err(|_| TrackerError::NotOnService)?;
        let url = format!("{}/anime/{mal_id}?fields=my_list_status", self.api_base);
        let resp = self
            .http
            .get(&url)
            .map_err(|err| TrackerError::Network(err.to_string()))?
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .send()
            .await
            .map_err(|err| TrackerError::Network(err.to_string()))?;
        let status = resp.status();
        if status == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(Self::map_error_status(status, &body));
        }

        #[derive(Deserialize)]
        struct Anime {
            my_list_status: Option<ListStatus>,
        }
        let anime: Anime = resp
            .json()
            .await
            .map_err(|err| TrackerError::Network(format!("MAL show decode: {err}")))?;
        Ok(anime.my_list_status.map(|ls| ls.into_remote(mal_id)))
    }

    async fn upsert(
        &self,
        account: &TrackerAccount,
        media_id: &str,
        patch: &EntryPatch,
    ) -> Result<RemoteEntry, TrackerError> {
        let token = self.bearer(account).await?;
        let mal_id: u32 = media_id.parse().map_err(|_| TrackerError::NotOnService)?;
        let url = format!("{}/anime/{mal_id}/my_list_status", self.api_base);
        // A field that is left out stays as MyAnimeList has it. `is_rewatching` is never
        // sent: see `EntryPatch::rewatching`.
        let mut form = vec![
            ("status", to_mal_status(patch.status).to_string()),
            ("num_watched_episodes", patch.progress.to_string()),
        ];
        if let Change::Set(score) = patch.score {
            form.push(("score", score_to_mal(score).to_string()));
        }
        if let Change::Set(count) = patch.rewatches {
            form.push(("num_times_rewatched", count.to_string()));
        }

        let resp = self
            .http
            .put(&url)
            .map_err(|err| TrackerError::Network(err.to_string()))?
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .form(&form)
            .send()
            .await
            .map_err(|err| TrackerError::Network(err.to_string()))?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(Self::map_error_status(status, &body));
        }

        // MyAnimeList answers with the entry as it is now. The update has been made either
        // way, so an answer that cannot be read is replaced by what was sent.
        let mut saved = match resp.json::<ListStatus>().await {
            Ok(entry) => entry.into_remote(mal_id),
            Err(_) => RemoteEntry {
                media_id: mal_id.to_string(),
                entry_id: None,
                anilist_id: None,
                mal_id: Some(MalId(mal_id)),
                status: patch.status,
                progress: patch.progress,
                score: match patch.score {
                    Change::Set(score) => score_from_mal(score_to_mal(score)),
                    Change::Keep => None,
                },
                started_on: None,
                finished_on: None,
                rewatches: match patch.rewatches {
                    Change::Set(count) => Some(count),
                    Change::Keep => None,
                },
                rewatching: patch.rewatching,
                updated_at: None,
            },
        };
        saved.updated_at = Some(unix_now());
        Ok(saved)
    }

    async fn delete(
        &self,
        account: &TrackerAccount,
        media_id: &str,
        _entry_id: Option<&str>,
    ) -> Result<(), TrackerError> {
        let token = self.bearer(account).await?;
        let url = format!("{}/anime/{media_id}/my_list_status", self.api_base);
        let resp = self
            .http
            .delete(&url)
            .map_err(|err| TrackerError::Network(err.to_string()))?
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .send()
            .await
            .map_err(|err| TrackerError::Network(err.to_string()))?;
        let status = resp.status();
        if status == StatusCode::NOT_FOUND || status.is_success() {
            return Ok(());
        }
        let body = resp.text().await.unwrap_or_default();
        Err(Self::map_error_status(status, &body))
    }
}
