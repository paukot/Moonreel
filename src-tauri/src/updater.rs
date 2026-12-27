// SPDX-License-Identifier: GPL-3.0-or-later
//! The updates of the app itself, put together from what the host knows. The rules are those of
//! `crates/updates`.

use std::sync::Arc;

use moonreel_common::http::HttpClient;
use moonreel_common::time::unix_now;
use moonreel_storage::settings::SettingsStore;
use moonreel_updates::{AppPlaces, AppUpdates, AppUpdatesParts};
use tauri::{AppHandle, Emitter};

use crate::engine::forward;
use crate::events::APP_UPDATE_EVENT;
use crate::overrides::Overrides;

/// What is known of a newer version, and whom this run asks for one.
pub struct Updater {
    pub service: Arc<AppUpdates>,
    origin: Origin,
}

impl Updater {
    /// Asks nobody yet.
    pub fn new(settings: Arc<SettingsStore>, version: &str, overrides: &Overrides) -> Self {
        let origin = Origin::of_this_run(overrides);
        let http = origin.client(version, &settings.current().proxy);
        let service = Arc::new(AppUpdates::new(AppUpdatesParts {
            settings,
            version: version.into(),
            places: origin.places(),
            can_install: false,
            repository: env!("CARGO_PKG_REPOSITORY").into(),
            http,
        }));
        Self { service, origin }
    }

    /// Takes the setting `network.proxy` from the next request on.
    pub fn set_proxy(&self, version: &str, proxy: &str) {
        self.service.set_client(self.origin.client(version, proxy));
    }
}

/// The schedule. Beside the start, which does not wait for it.
pub fn begin(updates: &Arc<AppUpdates>, accepted: impl Future<Output = ()> + Send + 'static) {
    let updates = updates.clone();
    tauri::async_runtime::spawn(async move {
        accepted.await;
        updates.run(unix_now).await;
    });
}

pub fn forward_events(app: &AppHandle, updates: &AppUpdates) {
    let app = app.clone();
    tauri::async_runtime::spawn(forward(updates.changes(), move |update| {
        // An event that cannot be sent has no page to reach.
        let _ = app.emit(APP_UPDATE_EVENT, update);
    }));
}

#[cfg(not(feature = "e2e"))]
struct Origin;

#[cfg(not(feature = "e2e"))]
impl Origin {
    /// Empty in a build that looks for no new version.
    const KEY: &str = env!("MOONREEL_UPDATER_KEY");

    fn of_this_run(_overrides: &Overrides) -> Self {
        Self
    }

    fn places(&self) -> Option<AppPlaces> {
        (!Self::KEY.is_empty()).then(AppPlaces::default)
    }

    fn client(&self, version: &str, proxy: &str) -> Option<HttpClient> {
        HttpClient::new(version, proxy)
            .inspect_err(|error| tracing::warn!(%error, "the updates of the app cannot connect"))
            .ok()
    }
}

/// An `e2e` build never takes the real key. It asks only the server on this machine it was given
/// with a key, both only beside a data folder of its own, and otherwise nobody.
#[cfg(feature = "e2e")]
struct Origin(Option<(std::net::SocketAddr, String)>);

#[cfg(feature = "e2e")]
impl Origin {
    fn of_this_run(overrides: &Overrides) -> Self {
        let server = overrides.data.as_ref().and(overrides.update);
        Self(server.zip(overrides.update_key.clone()))
    }

    fn places(&self) -> Option<AppPlaces> {
        let (address, _) = self.0.as_ref()?;
        Some(AppPlaces {
            stable: format!("http://{address}/stable.json"),
            beta: format!("http://{address}/beta.json"),
        })
    }

    fn client(&self, _version: &str, _proxy: &str) -> Option<HttpClient> {
        let (address, _) = self.0.as_ref()?;
        HttpClient::only_for_tests(&address.to_string()).ok()
    }
}

#[cfg(test)]
#[path = "updater_test.rs"]
mod updater_test;
