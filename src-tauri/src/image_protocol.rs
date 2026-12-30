// SPDX-License-Identifier: GPL-3.0-or-later
//! `moonreel-img://`, the only way a picture from elsewhere reaches the page
//! (docs/03-architecture.md, Images). Serves AniList cover/banner artwork from the catalog
//! and frames of local episode files, which are read and never written.

use std::path::Path;
use std::process::Stdio;

use moonreel_catalog::{CatalogError, FrameRoute, Image, ImageRoute};
use tauri::http::{HeaderValue, Method, Request, Response, StatusCode, header};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};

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
        responder.respond(answer(&state, &request).await);
    });
}

async fn answer(state: &AppState, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    if request.method() != Method::GET {
        return nothing(StatusCode::METHOD_NOT_ALLOWED);
    }
    let (Some(path), Ok(catalog)) = (path(request), state.catalog()) else {
        return nothing(StatusCode::NOT_FOUND);
    };
    let image = if let Some(route) = ImageRoute::parse(&path) {
        catalog.image(route).await
    } else if let Some(route) = FrameRoute::parse(&path) {
        episode_thumb(state, route).await
    } else if let Some(url) = anilist_asset_url(&path) {
        catalog.anilist_asset(&url).await
    } else {
        Err(CatalogError::NotFound)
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

/// `anilist-asset/<path>` stands for `https://s4.anilist.co/<path>`.
fn anilist_asset_url(path: &str) -> Option<String> {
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

async fn episode_thumb(state: &AppState, route: FrameRoute) -> Result<Image, CatalogError> {
    let not_there = |_| CatalogError::NotFound;
    let database = state.database().map_err(not_there)?;
    let file = database.local_file_by_id(route.file).await?;
    let file = file.ok_or(CatalogError::NotFound)?;
    let version = format!("{}:{}", file.size_bytes, file.mtime_unix);
    let frame = async {
        let _permit = state.thumb_limit().acquire_owned().await.ok()?;
        extract_frame(Path::new(&file.path)).await
    };
    let catalog = state.catalog().map_err(not_there)?;
    catalog.frame(route, &version, frame).await
}

/// One frame of `video_path` as a JPEG, by way of `ffmpeg`. The file is only read.
async fn extract_frame(video_path: &Path) -> Option<Vec<u8>> {
    use std::time::Duration;

    const FFMPEG_TIMEOUT: Duration = Duration::from_secs(15);

    if !tokio::fs::try_exists(video_path).await.unwrap_or(false) {
        return None;
    }

    async fn run_ffmpeg(video_path: &Path, timestamp: &str) -> Option<Vec<u8>> {
        let mut cmd = tokio::process::Command::new("ffmpeg");
        cmd.args(["-hide_banner", "-loglevel", "error", "-ss", timestamp, "-i"])
            .arg(video_path)
            .args(["-frames:v", "1", "-vf"])
            // Never wider than the video.
            .arg(format!("scale='min({},iw)':-2", FrameRoute::WIDEST))
            .args([
                "-q:v",
                "4",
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
        (output.status.success() && !output.stdout.is_empty()).then_some(output.stdout)
    }

    // Fast input-seek ~2m30s in to skip cold opens/intros; fall back to 10s for short clips.
    match run_ffmpeg(video_path, "00:02:30").await {
        Some(bytes) => Some(bytes),
        None => run_ffmpeg(video_path, "00:00:10").await,
    }
}

/// The page's helper builds the address with `convertFileSrc`, which escapes the slashes of
/// the route. Nothing else in a route is ever escaped.
fn path(request: &Request<Vec<u8>>) -> Option<String> {
    let uri = request.uri();
    if uri.query().is_some() {
        return None;
    }
    Some(uri.path().strip_prefix('/')?.replace("%2F", "/"))
}

fn picture(image: Image) -> Response<Vec<u8>> {
    let mut response = Response::new(image.bytes);
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(image.mime));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    // The web view keeps it in memory only, so a picture that changed at AniList is seen after
    // the next start at the latest (docs/appendix-b-open-spikes.md, S25).
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("max-age=31536000, immutable"),
    );
    response
}

fn nothing(status: StatusCode) -> Response<Vec<u8>> {
    let mut response = Response::new(Vec::new());
    *response.status_mut() = status;
    response
}
