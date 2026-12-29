// SPDX-License-Identifier: GPL-3.0-or-later
//! `moonreel-img://`, the only way a picture from elsewhere reaches the page
//! (docs/03-architecture.md, Images). Serves AniList cover/banner artwork from the catalog
//! and read-only cached video frame thumbnails for local episode files (`episode-thumb/<id>`).

use std::path::{Path, PathBuf};
use std::process::Stdio;

use moonreel_catalog::{Image, ImageRoute};
use tauri::http::{HeaderValue, Method, Request, Response, StatusCode, header};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};

use crate::folders::Folders;
use crate::state::AppState;

pub const SCHEME: &str = "moonreel-img";

#[cfg(test)]
#[path = "image_protocol_test.rs"]
mod image_protocol_test;

pub fn handle<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let images_dir = app.try_state::<Folders>().map(|f| f.paths.images());
        responder.respond(answer_with_cache(&state, images_dir.as_deref(), &request).await);
    });
}

async fn answer_with_cache(
    state: &AppState,
    images_dir: Option<&Path>,
    request: &Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    if request.method() != Method::GET {
        return nothing(StatusCode::METHOD_NOT_ALLOWED);
    }
    if let Some(file_id) = episode_thumb_id(request) {
        return match episode_thumb(state, images_dir, file_id).await {
            Some(image) => picture(image),
            None => nothing(StatusCode::NOT_FOUND),
        };
    }
    if let Some(url) = anilist_asset_url(request) {
        let image = match state.catalog() {
            Ok(catalog) => catalog.anilist_asset(&url).await,
            Err(_) => return nothing(StatusCode::NOT_FOUND),
        };
        return match image {
            Ok(image) => picture(image),
            Err(_) => nothing(StatusCode::NOT_FOUND),
        };
    }
    let Some(route) = route(request) else {
        return nothing(StatusCode::NOT_FOUND);
    };
    let image = match state.catalog() {
        Ok(catalog) => catalog.image(route).await,
        Err(_) => return nothing(StatusCode::NOT_FOUND),
    };
    match image {
        Ok(image) => picture(image),
        // The page shows its placeholder, and the next visit tries again.
        Err(error) => {
            tracing::debug!(%error, "no picture");
            nothing(StatusCode::NOT_FOUND)
        }
    }
}

/// Parses `anilist-asset/<path>` into `https://s4.anilist.co/<path>`.
fn anilist_asset_url(request: &Request<Vec<u8>>) -> Option<String> {
    let uri = request.uri();
    if uri.query().is_some() {
        return None;
    }
    let path = uri.path().strip_prefix('/')?.replace("%2F", "/");
    let suffix = path.strip_prefix("anilist-asset/")?;
    if suffix.is_empty()
        || suffix.contains("..")
        || suffix.contains('\\')
        || suffix.starts_with('/')
    {
        return None;
    }
    Some(format!("https://s4.anilist.co/{suffix}"))
}

/// Parses `episode-thumb/<file_id>` from the request URI.
fn episode_thumb_id(request: &Request<Vec<u8>>) -> Option<i64> {
    let uri = request.uri();
    if uri.query().is_some() {
        return None;
    }
    let path = uri.path().strip_prefix('/')?.replace("%2F", "/");
    let id = path.strip_prefix("episode-thumb/")?;
    id.parse::<i64>().ok().filter(|&n| n > 0)
}

async fn episode_thumb(state: &AppState, images_dir: Option<&Path>, file_id: i64) -> Option<Image> {
    let cache_path = images_dir.map(|dir| dir.join("ep-thumbs").join(format!("{file_id}.jpg")));
    if let Some(ref cached) = cache_path
        && let Ok(bytes) = tokio::fs::read(cached).await
        && !bytes.is_empty()
    {
        return Some(Image {
            bytes,
            mime: "image/jpeg",
        });
    }

    let db = state.database().ok()?;
    let file = db.local_file_by_id(file_id).await.ok()??;
    let video_path = PathBuf::from(file.path);

    let _permit = state.thumb_limit().acquire_owned().await.ok()?;
    // Re-check cache after acquiring permit in case another request just extracted it.
    if let Some(ref cached) = cache_path
        && let Ok(bytes) = tokio::fs::read(cached).await
        && !bytes.is_empty()
    {
        return Some(Image {
            bytes,
            mime: "image/jpeg",
        });
    }

    let bytes = extract_frame(&video_path, cache_path.as_deref()).await?;

    Some(Image {
        bytes,
        mime: "image/jpeg",
    })
}

/// Extracts a 320px-wide JPEG frame from `video_path` (strictly read-only) via `ffmpeg`,
/// bounded by a timeout and cached atomically inside Moonreel's own image cache directory.
async fn extract_frame(video_path: &Path, cache_path: Option<&Path>) -> Option<Vec<u8>> {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    const FFMPEG_TIMEOUT: Duration = Duration::from_secs(15);
    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

    if !tokio::fs::try_exists(video_path).await.unwrap_or(false) {
        return None;
    }

    async fn run_ffmpeg(video_path: &Path, timestamp: &str) -> Option<Vec<u8>> {
        let mut cmd = tokio::process::Command::new("ffmpeg");
        cmd.args(["-hide_banner", "-loglevel", "error", "-ss", timestamp, "-i"])
            .arg(video_path)
            .args([
                "-frames:v",
                "1",
                "-vf",
                "scale=320:-2",
                "-q:v",
                "5",
                "-f",
                "image2pipe",
                "-vcodec",
                "mjpeg",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);

        let output = tokio::time::timeout(FFMPEG_TIMEOUT, cmd.output())
            .await
            .ok()?
            .ok()?;
        if output.status.success() && !output.stdout.is_empty() {
            Some(output.stdout)
        } else {
            None
        }
    }

    // Fast input-seek ~2m30s in to skip cold opens/intros; fall back to 10s for short clips.
    let bytes = match run_ffmpeg(video_path, "00:02:30").await {
        Some(bytes) => bytes,
        None => run_ffmpeg(video_path, "00:00:10").await?,
    };
    if let Some(target) = cache_path
        && let Some(parent) = target.parent()
        && tokio::fs::create_dir_all(parent).await.is_ok()
    {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = target.with_extension(format!("jpg.{seq}.part"));
        if tokio::fs::write(&tmp, &bytes).await.is_ok() {
            let _ = tokio::fs::rename(&tmp, target).await;
        }
    }
    Some(bytes)
}

/// The page's helper builds the address with `convertFileSrc`, which escapes the slashes of
/// the route. Nothing else in a route is ever escaped.
fn route(request: &Request<Vec<u8>>) -> Option<ImageRoute> {
    let uri = request.uri();
    if uri.query().is_some() {
        return None;
    }
    let path = uri.path().strip_prefix('/')?;
    ImageRoute::parse(&path.replace("%2F", "/"))
}

fn picture(image: Image) -> Response<Vec<u8>> {
    let mut response = Response::new(image.bytes);
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(image.mime));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    // The same address shows another picture when AniList changes it.
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    response
}

fn nothing(status: StatusCode) -> Response<Vec<u8>> {
    let mut response = Response::new(Vec::new());
    *response.status_mut() = status;
    response
}
