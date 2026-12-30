// SPDX-License-Identifier: GPL-3.0-or-later

//! MyAnimeList OAuth2 (PKCE `plain`) tracker client (docs/08-metadata-and-trackers.md, MyAnimeList).

use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use moonreel_common::http::{HttpClient, HttpError, RequestBuilder, Response, StatusCode};
use moonreel_common::ids::MalId;
use moonreel_common::random::random_hex;
use moonreel_common::time::unix_now;
use moonreel_storage::{
    EntryDetails, HIGHEST_PRIORITY, LibraryStatus, ScoreFormat, TrackerAccount,
    TrackerAccountStatus, TrackerKind, sorted,
};
use serde::Deserialize;
use url::Url;

use crate::line::Line;
use crate::mal_account::{MalNumbers, MalProfile};
use crate::secrets::{StoredTokens, TokenStore, get_tokens_async, set_tokens_async};
use crate::sync::{from_mal_status, score_from_mal, score_to_mal, to_mal_status};
use crate::{
    Change, Client, EntryPatch, LoginDetails, LoginStart, RemoteEntry, RemoteList, Tracker,
    TrackerError, take_changes,
};

const AUTHORIZE_BASE: &str = "https://myanimelist.net/v1/oauth2/authorize";
const DEFAULT_TOKEN_URL: &str = "https://myanimelist.net/v1/oauth2/token";
const DEFAULT_API_BASE: &str = "https://api.myanimelist.net/v2";
/// Where the browser ends while this computer cannot wait for it at an address of its own.
pub const LINK_REDIRECT_URI: &str = "moonreel://auth/mal";
/// What an entry is not answered with unasked, with its braces as an address needs them.
const MORE_FIELDS: &str = "%7Bstart_date,finish_date,num_times_rewatched,priority,tags,comments%7D";
const MINUTE_S: i64 = 60;
const DAY_S: i64 = 24 * 60 * MINUTE_S;

/// The answer to a code and to a refresh token.
#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: Option<i64>,
}

impl TokenAnswer {
    fn stored(self) -> StoredTokens {
        StoredTokens {
            access_token: self.access_token,
            refresh_token: self.refresh_token,
            expires_at: self.expires_in.map(|lasts| unix_now() + lasts),
            lasts_s: self.expires_in,
        }
    }
}

async fn decode<T: for<'de> Deserialize<'de>>(
    resp: Response,
    what: &str,
) -> Result<T, TrackerError> {
    let read = resp.json().await;
    read.map_err(|err| TrackerError::Network(format!("MAL {what} decode: {err}")))
}

/// The user's entry for a show, as the list, a show and an update answer it.
#[derive(Deserialize)]
struct ListStatus {
    status: String,
    score: Option<u8>,
    num_episodes_watched: Option<u32>,
    is_rewatching: Option<bool>,
    /// Missing without a date.
    start_date: Option<String>,
    finish_date: Option<String>,
    num_times_rewatched: Option<u32>,
    priority: Option<u32>,
    tags: Option<Vec<String>>,
    comments: Option<String>,
    updated_at: Option<String>,
}

impl ListStatus {
    fn into_remote(self, mal_id: u32) -> RemoteEntry {
        RemoteEntry {
            media_id: mal_id.to_string(),
            entry_id: None,
            anilist_id: None,
            mal_id: Some(MalId(mal_id)),
            status: from_mal_status(&self.status, self.is_rewatching == Some(true)),
            progress: self.num_episodes_watched.unwrap_or(0),
            score: score_from_mal(self.score.unwrap_or(0)),
            details: EntryDetails {
                started_on: day(self.start_date),
                finished_on: day(self.finish_date),
                rewatches: self.num_times_rewatched,
                notes: self.comments,
                priority: self.priority.map(|priority| priority.min(HIGHEST_PRIORITY)),
                tags: self.tags.map(sorted),
                ..EntryDetails::default()
            },
            updated_at: self.updated_at.as_deref().and_then(seconds),
        }
    }
}

/// An empty text without a date. None of one that is known only in part, such as `2026-03`,
/// which is left alone.
fn day(date: Option<String>) -> Option<String> {
    let date = date.unwrap_or_default();
    (date.is_empty() || date.parse::<jiff::civil::Date>().is_ok()).then_some(date)
}

/// The Unix time of a text such as `2026-12-30T19:50:11+00:00`.
fn seconds(time: &str) -> Option<i64> {
    Some(time.parse::<jiff::Timestamp>().ok()?.as_second())
}

pub struct MalTracker {
    line: Line,
    tokens: Arc<dyn TokenStore>,
    token_url: String,
    api_base: String,
    /// Held while the token is renewed.
    renewing: tokio::sync::Mutex<()>,
}

impl MalTracker {
    pub fn new(line: Line, tokens: Arc<dyn TokenStore>) -> Self {
        Self {
            line,
            tokens,
            token_url: DEFAULT_TOKEN_URL.to_string(),
            api_base: DEFAULT_API_BASE.to_string(),
            renewing: tokio::sync::Mutex::default(),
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

    /// The access token to use, renewed when it runs out soon.
    async fn bearer(&self, account: &TrackerAccount) -> Result<String, TrackerError> {
        let stored = self.stored().await?;
        let now = unix_now();
        // MyAnimeList names an hour in its documentation and a month in its example. The time to
        // spare fits both.
        let spare = stored
            .lasts_s
            .map_or(MINUTE_S, |lasts| DAY_S.min(lasts / 10));
        if !stored.expires_at.is_some_and(|at| at <= now + spare) {
            return Ok(stored.access_token);
        }
        match self.renew(account, &stored.access_token).await {
            Ok(renewed) => Ok(renewed.unwrap_or(stored.access_token)),
            Err(error) if stored.expires_at.is_some_and(|at| at > now + MINUTE_S) => {
                tracing::warn!(%error, "the sign-in to MyAnimeList was not renewed yet");
                Ok(stored.access_token)
            }
            Err(error) => Err(error),
        }
    }

    async fn stored(&self) -> Result<StoredTokens, TrackerError> {
        get_tokens_async(&self.tokens, TrackerKind::Mal)
            .await?
            .ok_or_else(|| TrackerError::AuthExpired("not signed in to MyAnimeList".into()))
    }

    /// Gets another token in the place of `old`. None when there is nothing to renew it with.
    async fn renew(
        &self,
        account: &TrackerAccount,
        old: &str,
    ) -> Result<Option<String>, TrackerError> {
        // A refresh token is good for one use.
        let _alone = self.renewing.lock().await;
        let stored = self.stored().await?;
        if stored.access_token != old {
            return Ok(Some(stored.access_token));
        }
        let (Some(refresh_token), Some(client_id)) = (&stored.refresh_token, &account.client_id)
        else {
            return Ok(None);
        };
        let form = [
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", refresh_token),
        ];
        let resp = self
            .line
            .send(|http| Ok(http.post(&self.token_url)?.form(&form)))
            .await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(match Self::map_error_status(status, &body) {
                TrackerError::Rejected(why) => TrackerError::AuthExpired(why),
                error => error,
            });
        }
        let renewed: TokenAnswer = decode(resp, "refresh").await?;
        let access_token = renewed.access_token.clone();
        let mut tokens = renewed.stored();
        if tokens.refresh_token.is_none() {
            tokens.refresh_token = stored.refresh_token;
        }
        set_tokens_async(&self.tokens, TrackerKind::Mal, tokens).await?;
        Ok(Some(access_token))
    }

    /// Sends a request with the access token, and once more with a new one after a 401.
    async fn ask(
        &self,
        account: &TrackerAccount,
        request: impl Fn(&HttpClient) -> Result<RequestBuilder, HttpError>,
    ) -> Result<Response, TrackerError> {
        let token = self.bearer(account).await?;
        let resp = self
            .line
            .send(|http| Ok(request(http)?.bearer_auth(&token)))
            .await?;
        if resp.status() != StatusCode::UNAUTHORIZED {
            return Ok(resp);
        }
        let Some(token) = self.renew(account, &token).await? else {
            return Ok(resp);
        };
        self.line
            .send(|http| Ok(request(http)?.bearer_auth(&token)))
            .await
    }

    /// A list, page by page. With `since`, which needs the newest change first, only up to it.
    async fn read_list(
        &self,
        account: &TrackerAccount,
        query: &str,
        since: Option<i64>,
    ) -> Result<RemoteList, TrackerError> {
        const MAX_PAGES: usize = 50;
        let mut next_url = Some(format!(
            "{}/users/@me/animelist?fields=list_status{MORE_FIELDS}&nsfw=true&{query}",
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
            let resp = self.ask(account, |http| http.get(&url)).await?;
            let status = resp.status();
            if !status.is_success() {
                let body = resp.text().await.unwrap_or_default();
                return Err(Self::map_error_status(status, &body));
            }
            let page: Page = decode(resp, "list").await?;
            let entries = page
                .data
                .into_iter()
                .map(|item| item.list_status.into_remote(item.node.id));
            match since {
                None => out.extend(entries),
                Some(since) => {
                    if !take_changes(&mut out, entries, since) {
                        break;
                    }
                }
            }
            next_url = page.paging.and_then(|p| p.next);
        }

        Ok(RemoteList {
            entries: out,
            options: None,
        })
    }

    /// Asks for something and reads the answer.
    async fn read<T: for<'de> Deserialize<'de>>(
        &self,
        account: &TrackerAccount,
        path: &str,
        what: &str,
    ) -> Result<T, TrackerError> {
        let url = format!("{}{path}", self.api_base);
        let resp = self.ask(account, |http| http.get(&url)).await?;
        let status = resp.status();
        if status == StatusCode::NOT_FOUND {
            return Err(TrackerError::NotOnService);
        }
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(Self::map_error_status(status, &body));
        }
        decode(resp, what).await
    }

    /// The account with its numbers. A number that MyAnimeList leaves out is 0.
    pub(crate) async fn profile(
        &self,
        account: &TrackerAccount,
    ) -> Result<MalProfile, TrackerError> {
        #[derive(Deserialize)]
        struct User {
            name: String,
            #[serde(default)]
            anime_statistics: Statistics,
        }
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Statistics {
            num_items: u32,
            num_items_watching: u32,
            num_items_completed: u32,
            num_items_on_hold: u32,
            num_items_dropped: u32,
            num_items_plan_to_watch: u32,
            num_episodes: u32,
            num_days: f64,
            mean_score: f64,
        }
        let path = "/users/@me?fields=anime_statistics";
        let user: User = self.read(account, path, "statistics").await?;
        let of = user.anime_statistics;
        Ok(MalProfile {
            name: user.name,
            shows: of.num_items,
            episodes: of.num_episodes,
            days: of.num_days,
            mean_score: of.mean_score,
            watching: of.num_items_watching,
            completed: of.num_items_completed,
            on_hold: of.num_items_on_hold,
            dropped: of.num_items_dropped,
            planned: of.num_items_plan_to_watch,
        })
    }

    /// What MyAnimeList suggests to the user, the best first. It leaves adult shows out itself.
    pub(crate) async fn suggestions(
        &self,
        account: &TrackerAccount,
    ) -> Result<Vec<MalId>, TrackerError> {
        #[derive(Deserialize)]
        struct Page {
            data: Vec<Item>,
        }
        #[derive(Deserialize)]
        struct Item {
            node: Node,
        }
        #[derive(Deserialize)]
        struct Node {
            id: u32,
        }
        let path = "/anime/suggestions?limit=50";
        let page: Page = self.read(account, path, "suggestions").await?;
        Ok(page.data.iter().map(|item| MalId(item.node.id)).collect())
    }

    /// None for a show that is not there any more.
    pub(crate) async fn numbers(
        &self,
        account: &TrackerAccount,
        mal_id: MalId,
    ) -> Result<Option<MalNumbers>, TrackerError> {
        #[derive(Deserialize)]
        struct Anime {
            mean: Option<f64>,
            rank: Option<u32>,
            popularity: Option<u32>,
            num_list_users: Option<u32>,
            num_scoring_users: Option<u32>,
        }
        let path = format!(
            "/anime/{}?fields=mean,rank,popularity,num_list_users,num_scoring_users",
            mal_id.0
        );
        let anime: Anime = match self.read(account, &path, "show").await {
            Err(TrackerError::NotOnService) => return Ok(None),
            answer => answer?,
        };
        Ok(Some(MalNumbers {
            mal_id,
            mean: anime.mean,
            rank: anime.rank,
            popularity: anime.popularity,
            listed: anime.num_list_users,
            scored: anime.num_scoring_users,
        }))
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

    fn begin_login(
        &self,
        client: Client<'_>,
        loopback: Option<&str>,
    ) -> Result<LoginStart, TrackerError> {
        let verifier = make_pkce_verifier();
        let state = format!("mal-{}", random_hex(16));
        let redirect_uri = loopback.unwrap_or(LINK_REDIRECT_URI);
        let query = [
            ("response_type", "code"),
            ("client_id", client.id),
            ("state", &state),
            ("code_challenge", &verifier),
            ("code_challenge_method", "plain"),
            ("redirect_uri", redirect_uri),
        ];
        let url = Url::parse_with_params(AUTHORIZE_BASE, query)
            .map_err(|err| TrackerError::Network(err.to_string()))?;
        Ok(LoginStart {
            tracker: TrackerKind::Mal,
            authorize_url: url.into(),
            paste_url: None,
            details: LoginDetails {
                client_id: client.id.to_owned(),
                redirect_uri: redirect_uri.to_owned(),
                code_verifier: Some(verifier),
                state,
            },
        })
    }

    async fn finish_login(
        &self,
        credential: String,
        login: &LoginDetails,
    ) -> Result<TrackerAccount, TrackerError> {
        let verifier = login
            .code_verifier
            .as_deref()
            .ok_or(TrackerError::AuthStateMismatch)?;
        let form = [
            ("grant_type", "authorization_code"),
            ("client_id", &login.client_id),
            ("code", &credential),
            ("code_verifier", verifier),
            ("redirect_uri", &login.redirect_uri),
        ];
        let resp = self
            .line
            .send_now(|http| Ok(http.post(&self.token_url)?.form(&form)))
            .await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(Self::map_error_status(status, &body));
        }
        let tokens = decode::<TokenAnswer>(resp, "token").await?.stored();

        // Whose account it is.
        let me_url = format!("{}/users/@me", self.api_base);
        let me_resp = self
            .line
            .send_now(|http| Ok(http.get(&me_url)?.bearer_auth(&tokens.access_token)))
            .await?;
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
        let me: Me = decode(me_resp, "@me").await?;
        set_tokens_async(&self.tokens, TrackerKind::Mal, tokens).await?;

        Ok(TrackerAccount {
            tracker: TrackerKind::Mal,
            username: me.name,
            user_id: me.id.to_string(),
            client_id: Some(login.client_id.clone()),
            status: TrackerAccountStatus::Connected,
            last_synced_at: None,
            created_at: unix_now(),
            signed_in_until: None,
            score_format: Some(ScoreFormat::Ten),
            // The pictures are on a server that Moonreel does not talk to.
            avatar_url: None,
            title_language: None,
            unread: 0,
        })
    }

    async fn fetch_list(&self, account: &TrackerAccount) -> Result<RemoteList, TrackerError> {
        self.read_list(account, "limit=1000", None).await
    }

    async fn fetch_changes(
        &self,
        account: &TrackerAccount,
        since: i64,
    ) -> Result<RemoteList, TrackerError> {
        // The one just changed first, so that the reading can stop where it was the last time.
        self.read_list(account, "limit=100&sort=list_updated_at", Some(since))
            .await
    }

    async fn fetch_entry(
        &self,
        account: &TrackerAccount,
        media_id: &str,
    ) -> Result<Option<RemoteEntry>, TrackerError> {
        let mal_id: u32 = media_id.parse().map_err(|_| TrackerError::NotOnService)?;
        let url = format!(
            "{}/anime/{mal_id}?fields=my_list_status{MORE_FIELDS}",
            self.api_base
        );
        let resp = self.ask(account, |http| http.get(&url)).await?;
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
        let anime: Anime = decode(resp, "show").await?;
        Ok(anime.my_list_status.map(|ls| ls.into_remote(mal_id)))
    }

    async fn upsert(
        &self,
        account: &TrackerAccount,
        media_id: &str,
        patch: &EntryPatch,
    ) -> Result<RemoteEntry, TrackerError> {
        let mal_id: u32 = media_id.parse().map_err(|_| TrackerError::NotOnService)?;
        let url = format!("{}/anime/{mal_id}/my_list_status", self.api_base);
        // A field that is left out stays as MyAnimeList has it.
        let mut form = vec![
            ("status", to_mal_status(patch.status).to_string()),
            (
                "is_rewatching",
                (patch.status == LibraryStatus::Rewatching).to_string(),
            ),
            ("num_watched_episodes", patch.progress.to_string()),
        ];
        if let Change::Set(score) = patch.score {
            form.push(("score", score_to_mal(score).to_string()));
        }
        let details = &patch.details;
        let more = [
            // MyAnimeList's description of its API does not name the two dates. Should they be
            // ignored, the answer has none and the dates here stay.
            ("start_date", details.started_on.clone()),
            ("finish_date", details.finished_on.clone()),
            (
                "num_times_rewatched",
                details.rewatches.map(|count| count.to_string()),
            ),
            ("comments", details.notes.clone()),
            ("priority", details.priority.map(|value| value.to_string())),
            ("tags", details.tags.as_ref().map(|tags| tags.join(","))),
        ];
        form.extend(
            more.into_iter()
                .filter_map(|(name, value)| Some((name, value?))),
        );

        let resp = self
            .ask(account, |http| Ok(http.put(&url)?.form(&form)))
            .await?;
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
                details: details.clone(),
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
        let url = format!("{}/anime/{media_id}/my_list_status", self.api_base);
        let resp = self.ask(account, |http| http.delete(&url)).await?;
        let status = resp.status();
        if status == StatusCode::NOT_FOUND || status.is_success() {
            return Ok(());
        }
        let body = resp.text().await.unwrap_or_default();
        Err(Self::map_error_status(status, &body))
    }
}
