// SPDX-License-Identifier: GPL-3.0-or-later
//! `moonreel-img://`, the only way a picture from elsewhere reaches the page
//! (docs/03-architecture.md, Images). A request names a show and a size. Anything else about
//! it is decided by the catalog.

use moonreel_catalog::{Image, ImageRoute};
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
